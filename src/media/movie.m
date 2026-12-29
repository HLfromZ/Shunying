// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
#import <AVFoundation/AVFoundation.h>
#import <VideoToolbox/VideoToolbox.h>
#import <unistd.h>

// AVAssetWriter owns a hardware-backed pool. Keep one unsubmitted image so its
// duration is known even when recording stops during a long static scene.
@interface ShunyingMovie : NSObject {
@public
    AVAssetWriter *writer;
    AVAssetWriterInput *input;
    CVPixelBufferPoolRef pool;
    CVPixelBufferRef pending;
    CMVideoFormatDescriptionRef format;
    CMTime presentation;
    uint32_t width, height;
    int32_t fps;
    bool hdr;
}
- (BOOL)flushUntil:(int64_t)slot;
- (BOOL)copyFrame:(const uint8_t *)bytes;
@end

@implementation ShunyingMovie
- (BOOL)flushUntil:(int64_t)slot {
    if (!pending) return YES;
    CMSampleTimingInfo timing = {CMTimeSubtract(CMTimeMake(slot, fps),presentation),
                                 presentation,kCMTimeInvalid};
    CMSampleBufferRef sample = NULL;
    if (CMSampleBufferCreateReadyWithImageBuffer(NULL,pending,format,&timing,&sample) != noErr)
        return NO;
    CVPixelBufferRelease(pending);
    pending = NULL;
    // Backpressure is bounded and never runs on the UI thread.
    for (int i=0;i<2000 && writer.status==AVAssetWriterStatusWriting && !input.readyForMoreMediaData;i++)
        usleep(1000);
    BOOL ok = input.readyForMoreMediaData && [input appendSampleBuffer:sample];
    CFRelease(sample);
    return ok;
}

- (BOOL)copyFrame:(const uint8_t *)bytes {
    if (CVPixelBufferPoolCreatePixelBuffer(NULL,pool,&pending) != kCVReturnSuccess) return NO;
    if (CVPixelBufferLockBaseAddress(pending,0) != kCVReturnSuccess) return NO;
    if (hdr) {
        for (size_t plane=0;plane<2;plane++) {
            uint8_t *dst = CVPixelBufferGetBaseAddressOfPlane(pending,plane);
            const size_t stride=CVPixelBufferGetBytesPerRowOfPlane(pending,plane);
            const size_t rows=plane ? height/2 : height;
            const size_t row=width*2;
            if (stride==row) memcpy(dst,bytes,rows*row);
            else for (size_t y=0;y<rows;y++) memcpy(dst+y*stride,bytes+y*row,row);
            bytes+=rows*row;
        }
    } else {
        uint8_t *dst = CVPixelBufferGetBaseAddress(pending);
        const size_t stride=CVPixelBufferGetBytesPerRow(pending);
        for (size_t y=0;y<height;y++) {
            const uint32_t *src = (const uint32_t *)(bytes+y*width*4);
            uint32_t *row = (uint32_t *)(dst+y*stride);
            for (size_t x=0;x<width;x++) {
                uint32_t v=src[x];
                row[x]=(v&0xff00ff00u)|((v&255u)<<16)|((v>>16)&255u);
            }
        }
    }
    CVPixelBufferUnlockBaseAddress(pending,0);
    CVBufferSetAttachment(pending,kCVImageBufferColorPrimariesKey,
        hdr?kCVImageBufferColorPrimaries_ITU_R_2020:kCVImageBufferColorPrimaries_ITU_R_709_2,kCVAttachmentMode_ShouldPropagate);
    CVBufferSetAttachment(pending,kCVImageBufferTransferFunctionKey,
        hdr?kCVImageBufferTransferFunction_SMPTE_ST_2084_PQ:kCVImageBufferTransferFunction_ITU_R_709_2,kCVAttachmentMode_ShouldPropagate);
    CVBufferSetAttachment(pending,kCVImageBufferYCbCrMatrixKey,
        hdr?kCVImageBufferYCbCrMatrix_ITU_R_2020:kCVImageBufferYCbCrMatrix_ITU_R_709_2,kCVAttachmentMode_ShouldPropagate);
    return format || CMVideoFormatDescriptionCreateForImageBuffer(NULL,pending,&format)==noErr;
}
- (void)dealloc {
    if (writer.status==AVAssetWriterStatusWriting) [writer cancelWriting];
    if (pending) CVPixelBufferRelease(pending);
    if (pool) CVPixelBufferPoolRelease(pool);
    if (format) CFRelease(format);
}
@end

void *shunying_movie_open(const char *path,uint32_t w,uint32_t h,int32_t fps,bool hdr,uint64_t bitrate) {
    @autoreleasepool {
        ShunyingMovie *movie=[ShunyingMovie new];
        movie->width=w; movie->height=h; movie->fps=fps; movie->hdr=hdr;
        NSDictionary *properties=@{
            AVVideoAverageBitRateKey:@(bitrate),
            AVVideoAllowFrameReorderingKey:@NO,
            AVVideoExpectedSourceFrameRateKey:@(fps),
            AVVideoMaxKeyFrameIntervalKey:@(2*fps),
            AVVideoProfileLevelKey:hdr ? (__bridge NSString *)kVTProfileLevel_HEVC_Main10_AutoLevel :
                                         AVVideoProfileLevelH264HighAutoLevel
        };
        NSDictionary *color=@{
            AVVideoColorPrimariesKey:hdr?AVVideoColorPrimaries_ITU_R_2020:AVVideoColorPrimaries_ITU_R_709_2,
            AVVideoTransferFunctionKey:hdr?AVVideoTransferFunction_SMPTE_ST_2084_PQ:AVVideoTransferFunction_ITU_R_709_2,
            AVVideoYCbCrMatrixKey:hdr?AVVideoYCbCrMatrix_ITU_R_2020:AVVideoYCbCrMatrix_ITU_R_709_2
        };
        NSDictionary *settings=@{
            AVVideoCodecKey:hdr?AVVideoCodecTypeHEVC:AVVideoCodecTypeH264,
            AVVideoWidthKey:@(w),AVVideoHeightKey:@(h),
            AVVideoCompressionPropertiesKey:properties,AVVideoColorPropertiesKey:color
        };
        NSDictionary *attrs=@{
            (id)kCVPixelBufferPixelFormatTypeKey:@(hdr?kCVPixelFormatType_420YpCbCr10BiPlanarVideoRange:kCVPixelFormatType_32BGRA),
            (id)kCVPixelBufferWidthKey:@(w),(id)kCVPixelBufferHeightKey:@(h),
            (id)kCVPixelBufferIOSurfacePropertiesKey:@{}
        };
        if(CVPixelBufferPoolCreate(NULL,NULL,(__bridge CFDictionaryRef)attrs,&movie->pool)!=kCVReturnSuccess) return NULL;
        NSURL *url=[NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        AVAssetWriter *writer=[[AVAssetWriter alloc] initWithURL:url fileType:AVFileTypeMPEG4 error:NULL];
        if(![writer canApplyOutputSettings:settings forMediaType:AVMediaTypeVideo])return NULL;
        AVAssetWriterInput *input=[AVAssetWriterInput assetWriterInputWithMediaType:AVMediaTypeVideo outputSettings:settings];
        if(![writer canAddInput:input])return NULL;
        input.mediaTimeScale=6000;
        input.expectsMediaDataInRealTime=YES;
        [writer addInput:input];
        movie->writer=writer;
        movie->input=input;
        if (![writer startWriting]) return NULL;
        [writer startSessionAtSourceTime:kCMTimeZero];
        return (__bridge_retained void *)movie;
    }
}

bool shunying_movie_send(void *handle,const uint8_t *bytes,size_t len,int64_t slot) {
    @autoreleasepool {
        ShunyingMovie *movie=(__bridge ShunyingMovie *)handle;
        if (len!=(size_t)movie->width*movie->height*(movie->hdr?3:4))return false;
        if (![movie flushUntil:slot] || ![movie copyFrame:bytes])return false;
        movie->presentation=CMTimeMake(slot,movie->fps);
        return true;
    }
}

bool shunying_movie_close(void *handle,int64_t end) {
    @autoreleasepool {
        ShunyingMovie *movie=(__bridge_transfer ShunyingMovie *)handle;
        if (end<=0 || !movie->pending || ![movie flushUntil:end])return false;
        [movie->input markAsFinished];
        [movie->writer endSessionAtSourceTime:CMTimeMake(end,movie->fps)];
        dispatch_semaphore_t ready=dispatch_semaphore_create(0);
        [movie->writer finishWritingWithCompletionHandler:^{ dispatch_semaphore_signal(ready); }];
        dispatch_semaphore_wait(ready,DISPATCH_TIME_FOREVER);
        return movie->writer.status==AVAssetWriterStatusCompleted;
    }
}
