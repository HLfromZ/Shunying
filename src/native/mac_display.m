// SPDX-License-Identifier: Apache-2.0
// Modified for Shunying since the 0.3.9 reference. See docs/lineage.json and NOTICE.txt.
// Native frozen image under the transparent controls. Only touched on the AppKit thread.
#import <AppKit/AppKit.h>
#import <ImageIO/ImageIO.h>
#import <QuartzCore/QuartzCore.h>

static NSString *const layerName = @"Shunying.Backdrop";

static NSWindow *windowForTitle(const char *title) {
    NSString *key = [NSString stringWithUTF8String:title];
    for (NSWindow *window in NSApp.windows) {
        if ([window.title isEqualToString:key]) return window;
    }
    return nil;
}

static bool install(NSWindow *window, CGImageRef image, float opacity, bool hdr) {
    CALayer *root = window.contentView.layer;
    if (!root || !image || (hdr && CGImageGetContentHeadroom(image) <= 1.0f)) return false;
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    CALayer *photo = [CALayer layer];
    photo.name = layerName;
    photo.frame = root.bounds;
    photo.autoresizingMask = kCALayerWidthSizable | kCALayerHeightSizable;
    photo.contentsScale = window.backingScaleFactor;
    photo.contentsGravity = kCAGravityResize;
    photo.opacity = opacity;
    if (hdr) {
        // Older SDKs only declare wantsExtendedDynamicRangeContent.
#if defined(__MAC_26_0) && __MAC_OS_X_VERSION_MAX_ALLOWED >= __MAC_26_0
        if (@available(macOS 26.0, *)) {
            photo.preferredDynamicRange = CADynamicRangeHigh;
        } else
#endif
        {
            photo.wantsExtendedDynamicRangeContent = YES;
        }
    }
    photo.contents = (__bridge id)image;
    window.opaque = NO;
    window.backgroundColor = NSColor.clearColor;
    for (CALayer *layer in root.sublayers.copy) {
        if ([layer.name isEqual:layerName]) [layer removeFromSuperlayer];
        else layer.opaque = NO;
    }
    [root insertSublayer:photo atIndex:0];
    [CATransaction commit];
    return true;
}

// Copy once so the original can move to the editor while AppKit retains the image.
bool shunying_show_sdr(const char *title, const uint8_t *rgba, size_t w, size_t h) {
    NSWindow *window = windowForTitle(title);
    if (!window) return false;
    NSData *data = [NSData dataWithBytes:rgba length:w * h * 4];
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)data);
    if (!provider) return false;
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGImageRef frame = CGImageCreate(w, h, 8, 32, w * 4, space,
        kCGBitmapByteOrder32Big | kCGImageAlphaNoneSkipLast, provider, NULL, false,
        kCGRenderingIntentDefault);
    bool ok = install(window, frame, 1, false);
    CGImageRelease(frame);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    return ok;
}

bool shunying_show_pq(const char *title, const uint16_t *samples, size_t w, size_t h, float peak, void *owner, CGDataProviderReleaseDataCallback release) {
    NSWindow *window = windowForTitle(title);
    if (!window || peak <= 1.0f) {
        release(owner, samples, w * h * 8);
        return false;
    }
    CGDataProviderRef provider = CGDataProviderCreateWithData(owner, samples, w * h * 8, release);
    if (!provider) {
        release(owner, samples, w * h * 8);
        return false;
    }
    CGColorSpaceRef space = CGColorSpaceCreateWithName(kCGColorSpaceITUR_2100_PQ);
    CGImageRef frame = CGImageCreateWithContentHeadroom(
        peak, w, h, 16, 64, w * 8, space, kCGBitmapByteOrder16Little | kCGImageAlphaPremultipliedLast,
        provider, NULL, false, kCGRenderingIntentDefault);
    bool ok = install(window, frame, 1, true);
    CGImageRelease(frame);
    CGColorSpaceRelease(space);
    CGDataProviderRelease(provider);
    return ok;
}

bool shunying_show_encoded(const char *title, const uint8_t *bytes, size_t len, float opacity) {
    NSWindow *window = windowForTitle(title);
    if (!window) return false;
    NSData *data = [NSData dataWithBytes:bytes length:len];
    CGImageSourceRef source = CGImageSourceCreateWithData((__bridge CFDataRef)data, NULL);
    if (!source) return false;
    NSDictionary *options = @{
        (__bridge NSString *)kCGImageSourceDecodeRequest : (__bridge NSString *)kCGImageSourceDecodeToHDR,
        (__bridge NSString *)kCGImageSourceShouldAllowFloat : @YES
    };
    CGImageRef frame = CGImageSourceCreateImageAtIndex(source, 0, (__bridge CFDictionaryRef)options);
    bool ok = install(window, frame, opacity, true);
    CGImageRelease(frame);
    CFRelease(source);
    return ok;
}

void shunying_set_opacity(const char *title, float value) {
    for (CALayer *layer in windowForTitle(title).contentView.layer.sublayers) {
        if (![layer.name isEqual:layerName]) continue;
        [CATransaction begin];
        [CATransaction setDisableActions:YES];
        layer.opacity = value;
        [CATransaction commit];
        break;
    }
}

void sy_viewport(const char *name,float x,float y,float w,float h){
  NSWindow *window=windowForTitle(name);
  [CATransaction begin];[CATransaction setDisableActions:YES];
  for(CALayer *a in window.contentView.layer.sublayers){
    if([a.name isEqual:layerName]) a.contentsRect=CGRectMake(x,y,w,h);
  }
  [CATransaction commit];
}

void sy_image_frame(const char *name,float x,float y,float w,float h){
    CALayer *root=windowForTitle(name).contentView.layer;
    CGSize size=root.bounds.size;
    [CATransaction begin];
    [CATransaction setDisableActions:YES];
    for(CALayer *photo in root.sublayers){
        if(![photo.name isEqual:layerName]) continue;
        photo.autoresizingMask=kCALayerNotSizable;
        photo.frame=CGRectMake(x*size.width,(root.geometryFlipped?y:1-y-h)*size.height,w*size.width,h*size.height);
        break;
    }
    [CATransaction commit];
}
