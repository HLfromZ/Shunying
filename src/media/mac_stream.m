// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
#import <ScreenCaptureKit/ScreenCaptureKit.h>
#import <AppKit/AppKit.h>

// A menu-only process may have no entry in SCShareableContent when the
// filter is created. Keep a clear, non-interactive window until the source
// is resolved so new annotation windows also belong to an excluded app.
void *shunying_recording_anchor(void) {
    NSPanel *panel=[[NSPanel alloc] initWithContentRect:NSMakeRect(1,1,4,4)
        styleMask:NSWindowStyleMaskBorderless|NSWindowStyleMaskNonactivatingPanel
        backing:NSBackingStoreBuffered defer:NO];
    panel.opaque=NO;
    panel.backgroundColor=NSColor.clearColor;
    panel.ignoresMouseEvents=YES;
    panel.hasShadow=NO;
    panel.animationBehavior=NSWindowAnimationBehaviorNone;
    panel.releasedWhenClosed=NO;
    [panel orderFrontRegardless];
    return (__bridge_retained void *)panel;
}
void shunying_release_anchor(void *handle) {
    NSPanel *panel=(__bridge_transfer NSPanel *)handle;
    [panel orderOut:nil];
}

#import <AVFoundation/AVFoundation.h>
#import <CoreMedia/CoreMedia.h>
#import <CoreVideo/CoreVideo.h>
#import <unistd.h>
#import <Metal/Metal.h>

// Metal reads the IOSurface directly. The CPU only sees the packed output.
@interface ShunyingVideo : NSObject {
    id<MTLCommandQueue> commands;
    id<MTLComputePipelineState> pipeline;
    id<MTLBuffer> output, codes;
    CVMetalTextureCacheRef cache;
    uint32_t size[2];
    MTLSize grid;
}
- (BOOL)prepare:(NSString *)code width:(uint32_t)w height:(uint32_t)h table:(const float *)table;
- (BOOL)convert:(CVPixelBufferRef)frame to:(uint8_t *)dst length:(size_t)length;
@end

@implementation ShunyingVideo
- (BOOL)prepare:(NSString *)code width:(uint32_t)w height:(uint32_t)h table:(const float *)table {
    id<MTLDevice> device = MTLCreateSystemDefaultDevice();
    if (!device) return NO;
    commands = [device newCommandQueue];
    NSError *error = nil;
    id<MTLLibrary> lib = [device newLibraryWithSource:code options:nil error:&error];
    if (!lib) { NSLog(@"Shunying video: %@",error.localizedDescription); return NO; }
    id<MTLFunction> kernel = [lib newFunctionWithName:table ? @"packHDR" : @"packSDR"];
    if (!kernel) return NO;
    pipeline = [device newComputePipelineStateWithFunction:kernel error:&error];
    if (!pipeline || !commands) return NO;
    if (CVMetalTextureCacheCreate(NULL,NULL,device,NULL,&cache) != kCVReturnSuccess) return NO;
    if (table) {
        codes = [device newBufferWithBytes:table length:65536*sizeof(float) options:MTLResourceStorageModeShared];
        if (!codes) return NO;
    }
    output = [device newBufferWithLength:(size_t)w*h*(table?3:4) options:MTLResourceStorageModeShared];
    size[0]=w; size[1]=h;
    grid=MTLSizeMake(table?w/2:w,table?h/2:h,1);
    return output!=nil;
}
- (BOOL)convert:(CVPixelBufferRef)frame to:(uint8_t *)dst length:(size_t)length {
    if (length!=output.length) return NO;
    CVMetalTextureRef backing = NULL;
    CVReturn result = CVMetalTextureCacheCreateTextureFromImage(NULL,cache,frame,NULL,
        MTLPixelFormatRGBA16Float,CVPixelBufferGetWidth(frame),CVPixelBufferGetHeight(frame),0,&backing);
    if (result != kCVReturnSuccess || !backing) return NO;
    id<MTLCommandBuffer> cmd = [commands commandBuffer];
    id<MTLComputeCommandEncoder> pass = [cmd computeCommandEncoder];
    [pass setComputePipelineState:pipeline];
    [pass setTexture:CVMetalTextureGetTexture(backing) atIndex:0];
    [pass setBuffer:output offset:0 atIndex:0];
    if (codes) [pass setBuffer:codes offset:0 atIndex:1];
    [pass setBytes:size length:sizeof(size) atIndex:2];
    [pass dispatchThreads:grid threadsPerThreadgroup:MTLSizeMake(16,16,1)];
    [pass endEncoding];
    [cmd commit];
    [cmd waitUntilCompleted];
    CFRelease(backing);
    if (cmd.status!=MTLCommandBufferStatusCompleted) return NO;
    memcpy(dst,output.contents,length);
    return YES;
}
- (void)dealloc { if (cache) CFRelease(cache); }
@end

// Retain only the newest complete frame. The UI never waits for capture.
@interface ShunyingFrames : NSObject <SCStreamOutput, SCStreamDelegate> {
@public
    NSCondition *ready;
    ShunyingVideo *video;
    CVPixelBufferRef latest;
    uint64_t latestTime;
    NSMutableData *sound, *microphone;
    AVAudioConverter *micConverter;
    BOOL failed;
    NSUInteger width, height;
}
@property (strong) SCStream *stream;
@property (strong) SCStream *playback;
@end

@implementation ShunyingFrames
- (instancetype)init {
    if ((self = [super init])) ready = [NSCondition new];
    return self;
}
- (void)stream:(SCStream *)stream didStopWithError:(NSError *)error { [self interrupted]; }
- (void)interrupted {
    [ready lock];
    failed = YES;
    [ready signal];
    [ready unlock];
}
// The microphone uses the device format, independent of the playback format.
// Preserve converter state between packets (including 44.1 kHz USB devices).
- (BOOL)appendMicrophone:(CMSampleBufferRef)sample {
    const AudioStreamBasicDescription *desc = CMAudioFormatDescriptionGetStreamBasicDescription(
        CMSampleBufferGetFormatDescription(sample));
    CMItemCount frames = CMSampleBufferGetNumSamples(sample);
    if (frames <= 0) return YES;
    if (!desc || desc->mFormatID != kAudioFormatLinearPCM || desc->mSampleRate <= 0) return NO;
    AVAudioFormat *format = [[AVAudioFormat alloc] initWithStreamDescription:desc];
    if (!format) return NO;
    AVAudioPCMBuffer *input = [[AVAudioPCMBuffer alloc] initWithPCMFormat:format frameCapacity:(AVAudioFrameCount)frames];
    if (!input) return NO;
    input.frameLength = (AVAudioFrameCount)frames;
    if (CMSampleBufferCopyPCMDataIntoAudioBufferList(sample, 0, (int32_t)frames,
                                                      input.mutableAudioBufferList) != noErr) return NO;
    if (![micConverter.inputFormat isEqual:format]) {
        AVAudioFormat *mono = [[AVAudioFormat alloc] initStandardFormatWithSampleRate:48000 channels:1];
        micConverter = [[AVAudioConverter alloc] initFromFormat:format toFormat:mono];
        if (!micConverter) return NO;
        micConverter.downmix = YES;
    }
    AVAudioFrameCount capacity = (AVAudioFrameCount)ceil(frames * 48000.0 / desc->mSampleRate) + 64;
    AVAudioPCMBuffer *out = [[AVAudioPCMBuffer alloc] initWithPCMFormat:micConverter.outputFormat
                                                         frameCapacity:capacity];
    if (!out) return NO;
    __block BOOL supplied = NO;
    AVAudioConverterOutputStatus result = [micConverter convertToBuffer:out error:NULL
        withInputFromBlock:^AVAudioBuffer *(AVAudioPacketCount count, AVAudioConverterInputStatus *status) {
            (void)count;
            if (supplied) {
                *status = AVAudioConverterInputStatus_NoDataNow;
                return nil;
            }
            supplied = YES;
            *status = AVAudioConverterInputStatus_HaveData;
            return input;
        }];
    if (result == AVAudioConverterOutputStatus_Error) return NO;
    @synchronized (microphone) {
        if (microphone.length > 48000*4*3) [microphone setLength:0];
        [microphone appendBytes:out.floatChannelData[0] length:out.frameLength * sizeof(float)];
    }
    return YES;
}
- (void)stream:(SCStream *)stream didOutputSampleBuffer:(CMSampleBufferRef)sample ofType:(SCStreamOutputType)type {
    if (!CMSampleBufferIsValid(sample)) return;
    if (type == SCStreamOutputTypeMicrophone) {
        if (![self appendMicrophone:sample]) [self interrupted];
        return;
    }
    if (type == SCStreamOutputTypeAudio) {
        const AudioStreamBasicDescription *fmt = CMAudioFormatDescriptionGetStreamBasicDescription(
            CMSampleBufferGetFormatDescription(sample));
        const CMItemCount n = CMSampleBufferGetNumSamples(sample);
        if (n <= 0) return;
        if (!fmt || !(fmt->mFormatFlags & kAudioFormatFlagIsFloat) || fmt->mBitsPerChannel != 32 ||
            fmt->mChannelsPerFrame != 2 || fmt->mSampleRate != 48000) {
            [self interrupted];
            return;
        }
        struct { AudioBufferList list; AudioBuffer extra; } buffers = {0};
        CMBlockBufferRef owner = NULL;
        OSStatus status = CMSampleBufferGetAudioBufferListWithRetainedBlockBuffer(
            sample,NULL,&buffers.list,sizeof(buffers),NULL,NULL,0,&owner);
        if (status != noErr) {
            [self interrupted];
            return;
        }
        @synchronized (sound) {
            // Bound the queue while a video encoder starts or stalls.
            if (sound.length > 48000*8*3) [sound setLength:0];
            AudioBuffer *b = buffers.list.mBuffers;
            if (buffers.list.mNumberBuffers == 2) {
                NSUInteger offset = sound.length;
                [sound increaseLengthBy:n*8];
                float *out = (float *)((uint8_t *)sound.mutableBytes+offset);
                for (CMItemCount i=0;i<n;i++) {
                    out[2*i] = ((float *)b[0].mData)[i];
                    out[2*i+1] = ((float *)b[1].mData)[i];
                }
            } else if (buffers.list.mNumberBuffers==1) {
                [sound appendBytes:b[0].mData length:n*8];
            }
        }
        if (owner) CFRelease(owner);
        return;
    }
    if (type != SCStreamOutputTypeScreen) return;
    NSArray *info = (__bridge NSArray *)CMSampleBufferGetSampleAttachmentsArray(sample, false);
    NSNumber *status = info.firstObject[SCStreamFrameInfoStatus];
    if (status && status.integerValue != SCFrameStatusComplete) return;
    CVPixelBufferRef frame = CMSampleBufferGetImageBuffer(sample);
    if (!frame) return;
    [ready lock];
    if (latest) CVPixelBufferRelease(latest);
    latest = CVPixelBufferRetain(frame);
    latestTime = CMTimeConvertScale(CMSampleBufferGetPresentationTimeStamp(sample), 1000000000,
                                    kCMTimeRoundingMethod_Default).value;
    [ready signal];
    [ready unlock];
}
- (void)dealloc {
    if (latest) CVPixelBufferRelease(latest);
}
@end

// Return immediately so stopping a recording can cancel a pending permission wait.
int shunying_microphone_status(bool request) {
    @autoreleasepool {
        AVAuthorizationStatus status = [AVCaptureDevice authorizationStatusForMediaType:AVMediaTypeAudio];
        if (status == AVAuthorizationStatusAuthorized) {
            return [AVCaptureDevice defaultDeviceWithMediaType:AVMediaTypeAudio] ? 1 : -2;
        }
        if (status != AVAuthorizationStatusNotDetermined) return -1;
        if (request) {
            dispatch_async(dispatch_get_main_queue(), ^{
                [AVCaptureDevice requestAccessForMediaType:AVMediaTypeAudio completionHandler:^(BOOL granted) { (void)granted; }];
            });
        }
        return 0;
    }
}

static BOOL startStream(SCStream *stream) {
    dispatch_semaphore_t started = dispatch_semaphore_create(0);
    __block BOOL ok = NO;
    [stream startCaptureWithCompletionHandler:^(NSError *error) {
        ok = !error;
        if (error) NSLog(@"Shunying capture: %@", error.localizedDescription);
        dispatch_semaphore_signal(started);
    }];
    return !dispatch_semaphore_wait(started, dispatch_time(DISPATCH_TIME_NOW, 4*NSEC_PER_SEC)) && ok;
}

void *shunying_stream_open(uint32_t displayID, uint32_t x, uint32_t y, uint32_t w, uint32_t h,
                           double scale, bool cursor, bool hdr, bool audio, bool mic, uint32_t fps, uint32_t windowID) {
    @autoreleasepool {
        if (!CGPreflightScreenCaptureAccess()) return NULL;
        dispatch_semaphore_t available = dispatch_semaphore_create(0);
        __block SCShareableContent *content = nil;
        [SCShareableContent getShareableContentExcludingDesktopWindows:NO onScreenWindowsOnly:NO
             completionHandler:^(SCShareableContent *c, NSError *error) {
                 content = error ? nil : c;
                 dispatch_semaphore_signal(available);
             }];
        if (dispatch_semaphore_wait(available, dispatch_time(DISPATCH_TIME_NOW, 3*NSEC_PER_SEC))) return NULL;
        SCDisplay *display = nil;
        for (SCDisplay *d in content.displays) if (d.displayID == displayID) display = d;
        if (!display) return NULL;
        NSMutableArray *own = [NSMutableArray array];
        NSMutableArray *pins = [NSMutableArray array];
        for (SCRunningApplication *app in content.applications)
            if (app.processID == getpid()) [own addObject:app];
        for (SCWindow *window in content.windows)
            if (window.owningApplication.processID == getpid() && [window.title hasPrefix:@"Shunying | Pin "])
                [pins addObject:window];
        SCContentFilter *desktop = [[SCContentFilter alloc] initWithDisplay:display
                                    excludingApplications:own exceptingWindows:pins];
        SCContentFilter *filter = desktop;
        CGRect area = CGRectMake(x/scale, y/scale, w/scale, h/scale);
        if (windowID) {
            // Never fall back to recording other windows if the chosen one disappears.
            SCWindow *target = nil;
            for (SCWindow *window in content.windows) if (window.windowID == windowID) target = window;
            if (!target) return NULL;
            area = CGRectOffset(area, display.frame.origin.x, display.frame.origin.y);
            if (!CGRectContainsRect(CGRectInset(target.frame, -0.5, -0.5), area)) return NULL;
            area = CGRectOffset(area, -target.frame.origin.x, -target.frame.origin.y);
            filter = [[SCContentFilter alloc] initWithDesktopIndependentWindow:target];
        }
        SCStreamConfiguration *cfg = hdr
            ? [SCStreamConfiguration streamConfigurationWithPreset:SCStreamConfigurationPresetCaptureHDRStreamLocalDisplay]
            : [SCStreamConfiguration new];
        cfg.width = w;
        cfg.height = h;
        cfg.sourceRect = area;
        cfg.ignoreShadowsSingleWindow = YES;
        // Linear RGhA from SCStream clips EDR at 1.0 on macOS. Request PQ
        // so that even bright samples fit inside the stream's nominal range.
        cfg.colorSpaceName = hdr ? kCGColorSpaceITUR_2100_PQ : kCGColorSpaceExtendedLinearITUR_2020;
        cfg.pixelFormat = kCVPixelFormatType_64RGBAHalf;
        // High-rate recordings consume fresh frames on arrival. Let ProMotion
        // deliver all available updates and sample by their presentation time.
        cfg.minimumFrameInterval = fps > 30 ? kCMTimeZero : CMTimeMake(1, fps);
        cfg.showsCursor = cursor;
        cfg.capturesAudio = audio && !windowID;
        cfg.captureMicrophone = mic;
        cfg.channelCount = 2;
        cfg.sampleRate = 48000;
        cfg.queueDepth = fps > 30 ? 5 : 3;
        ShunyingFrames *sink = [ShunyingFrames new];
        sink->width = w;
        sink->height = h;
        sink.stream = [[SCStream alloc] initWithFilter:filter configuration:cfg delegate:sink];
        NSError *error = nil;
        dispatch_queue_t queue = dispatch_queue_create("dev.shunying.frames", DISPATCH_QUEUE_SERIAL);
        if (![sink.stream addStreamOutput:sink type:SCStreamOutputTypeScreen sampleHandlerQueue:queue error:&error]) return NULL;
        if (audio) {
            sink->sound = [NSMutableData data];
            dispatch_queue_t soundQueue = dispatch_queue_create("dev.shunying.playback", DISPATCH_QUEUE_SERIAL);
            // A window filter restricts playback to its owner. Keep system sound
            // independent with an audio-only stream when recording one window.
            if (windowID) {
                SCStreamConfiguration *playbackConfig = [SCStreamConfiguration new];
                playbackConfig.capturesAudio = YES;
                playbackConfig.channelCount = 2;
                playbackConfig.sampleRate = 48000;
                sink.playback = [[SCStream alloc] initWithFilter:desktop configuration:playbackConfig delegate:sink];
                if (!sink.playback) {
                    sink.stream = nil;
                    return NULL;
                }
            }
            SCStream *source = sink.playback ?: sink.stream;
            if (![source addStreamOutput:sink type:SCStreamOutputTypeAudio sampleHandlerQueue:soundQueue error:&error]) {
                sink.playback = nil;
                sink.stream = nil;
                return NULL;
            }
        }
        if (mic) {
            sink->microphone = [NSMutableData data];
            dispatch_queue_t micQueue = dispatch_queue_create("dev.shunying.microphone", DISPATCH_QUEUE_SERIAL);
            if (![sink.stream addStreamOutput:sink type:SCStreamOutputTypeMicrophone sampleHandlerQueue:micQueue error:&error]) {
                sink.playback = nil;
                sink.stream = nil;
                return NULL;
            }
        }
        if (!startStream(sink.stream) || (sink.playback && !startStream(sink.playback))) {
            [sink.playback stopCaptureWithCompletionHandler:nil];
            [sink.stream stopCaptureWithCompletionHandler:nil];
            sink.playback = nil;
            sink.stream = nil;
            return NULL;
        }
        return (__bridge_retained void *)sink;
    }
}

bool shunying_stream_pack(void *handle, const uint8_t *source, size_t length,
                          uint32_t w, uint32_t h, const float *table) {
    @autoreleasepool {
        ShunyingFrames *sink = (__bridge ShunyingFrames *)handle;
        NSString *code = [[NSString alloc] initWithBytes:source length:length encoding:NSUTF8StringEncoding];
        ShunyingVideo *video = [ShunyingVideo new];
        if (![video prepare:code width:w height:h table:table]) return false;
        sink->video = video;
        return true;
    }
}

int shunying_stream_read(void *handle, uint8_t *dst, size_t len, int timeout_ms, uint64_t *timestamp) {
    @autoreleasepool {
        ShunyingFrames *sink = (__bridge ShunyingFrames *)handle;
        [sink->ready lock];
        if (!sink->latest && !sink->failed && timeout_ms > 0)
            [sink->ready waitUntilDate:[NSDate dateWithTimeIntervalSinceNow:timeout_ms/1000.0]];
        CVPixelBufferRef frame = sink->latest;
        *timestamp = sink->latestTime;
        sink->latest = NULL;
        BOOL failed = sink->failed;
        [sink->ready unlock];
        if (!frame) return failed ? -1 : 0;
        if (sink->video) {
            BOOL ok = CVPixelBufferGetWidth(frame)==sink->width && CVPixelBufferGetHeight(frame)==sink->height &&
                      [sink->video convert:frame to:dst length:len];
            CVPixelBufferRelease(frame);
            return ok?1:-1;
        }
        const size_t row = sink->width * 8;
        int result = -1;
        if (len == row * sink->height && CVPixelBufferGetWidth(frame) == sink->width &&
            CVPixelBufferGetHeight(frame) == sink->height &&
            CVPixelBufferGetPixelFormatType(frame) == kCVPixelFormatType_64RGBAHalf &&
            CVPixelBufferLockBaseAddress(frame, kCVPixelBufferLock_ReadOnly) == kCVReturnSuccess) {
            const uint8_t *src = CVPixelBufferGetBaseAddress(frame);
            const size_t stride = CVPixelBufferGetBytesPerRow(frame);
            for (size_t j = 0; j < sink->height; j++) memcpy(dst + row*j, src + stride*j, row);
            CVPixelBufferUnlockBaseAddress(frame, kCVPixelBufferLock_ReadOnly);
            result = 1;
        }
        CVPixelBufferRelease(frame);
        return result;
    }
}

int shunying_stream_audio(void *handle, bool mic, float *dst, int capacity) {
    ShunyingFrames *sink = (__bridge ShunyingFrames *)handle;
    NSMutableData *buffer = mic ? sink->microphone : sink->sound;
    @synchronized(buffer) {
        NSUInteger bytes = MIN((NSUInteger)capacity*sizeof(float), buffer.length);
        if (!bytes) return 0;
        memcpy(dst, buffer.bytes, bytes);
        [buffer replaceBytesInRange:NSMakeRange(0,bytes) withBytes:NULL length:0];
        return (int)(bytes/sizeof(float));
    }
}

void shunying_stream_close(void *handle) {
    @autoreleasepool {
        ShunyingFrames *sink = (__bridge_transfer ShunyingFrames *)handle;
        SCStream *stream = sink.stream;
        sink.stream = nil;
        if (sink->microphone) [stream removeStreamOutput:sink type:SCStreamOutputTypeMicrophone error:NULL];
        if (sink->sound) [(sink.playback ?: stream) removeStreamOutput:sink type:SCStreamOutputTypeAudio error:NULL];
        [sink.playback stopCaptureWithCompletionHandler:nil];
        sink.playback = nil;
        [stream removeStreamOutput:sink type:SCStreamOutputTypeScreen error:NULL];
        [stream stopCaptureWithCompletionHandler:nil];
    }
}
