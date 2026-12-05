#import <Foundation/Foundation.h>
#import <QuartzCore/QuartzCore.h>
#import <stdbool.h>
#import <stdint.h>

typedef int32_t (*KatangFrameCallback)(double target_timestamp_seconds, void *context);

@interface KatangDisplayLinkTarget : NSObject

@property(nonatomic, assign) KatangFrameCallback callback;
@property(nonatomic, assign) void *context;
@property(nonatomic, strong) CADisplayLink *displayLink;

- (instancetype)initWithCallback:(KatangFrameCallback)callback context:(void *)context;
- (void)displayLinkDidFire:(CADisplayLink *)sender;

@end

@implementation KatangDisplayLinkTarget

- (instancetype)initWithCallback:(KatangFrameCallback)callback context:(void *)context {
    self = [super init];
    if (self != nil) {
        _callback = callback;
        _context = context;
        _displayLink = [CADisplayLink displayLinkWithTarget:self
                                                   selector:@selector(displayLinkDidFire:)];
        [_displayLink addToRunLoop:[NSRunLoop mainRunLoop]
                           forMode:NSRunLoopCommonModes];
        _displayLink.paused = YES;
    }
    return self;
}

- (void)displayLinkDidFire:(CADisplayLink *)sender {
    KatangFrameCallback callback = self.callback;
    if (callback == NULL) {
        sender.paused = YES;
        return;
    }

    int32_t keepRunning = callback(sender.targetTimestamp, self.context);
    sender.paused = (keepRunning == 0);
}

@end

void *katang_display_link_create(KatangFrameCallback callback, void *context) {
    if (callback == NULL || ![NSThread isMainThread]) {
        return NULL;
    }

    KatangDisplayLinkTarget *target =
        [[KatangDisplayLinkTarget alloc] initWithCallback:callback context:context];
    if (target == nil || target.displayLink == nil) {
        return NULL;
    }

    return (__bridge_retained void *)target;
}

void katang_display_link_set_paused(void *handle, bool paused) {
    if (handle == NULL) {
        return;
    }

    KatangDisplayLinkTarget *target = (__bridge KatangDisplayLinkTarget *)handle;
    target.displayLink.paused = paused;
}

void katang_display_link_invalidate(void *handle) {
    if (handle == NULL) {
        return;
    }

    KatangDisplayLinkTarget *target = (__bridge KatangDisplayLinkTarget *)handle;
    target.callback = NULL;
    target.context = NULL;
    [target.displayLink invalidate];
    target.displayLink = nil;
}

void katang_display_link_destroy(void *handle) {
    if (handle == NULL) {
        return;
    }

    KatangDisplayLinkTarget *target = (__bridge_transfer KatangDisplayLinkTarget *)handle;
    target.callback = NULL;
    target.context = NULL;
    [target.displayLink invalidate];
    target.displayLink = nil;
}
