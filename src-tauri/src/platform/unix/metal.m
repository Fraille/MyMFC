#import <IOKit/IOKitLib.h>
#import <Metal/Metal.h>
#import <CoreGraphics/CoreGraphics.h>

#import "smc/GPUTemperature.h"
#include <math.h>

// Read only the elapsed time. No input events are captured.
double mymfc_idle_seconds(void) {
    return CGEventSourceSecondsSinceLastEventType(
        kCGEventSourceStateCombinedSessionState, kCGAnyInputEventType);
}

// Query the same default GPU as MFCMetalMiner. No command queues or GPU work.
double mymfc_metal_temperature(void) {
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device || !device.hasUnifiedMemory) return NAN;
        return mfcReadGPUTemperature();
    }
}

// The registry exposes machine-wide utilization and GPU use of unified memory.
// An absent property must not turn into a zero reading.
void mymfc_gpu_stats(double *usage, double *bytes) {
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device || !device.hasUnifiedMemory) return;
        io_service_t service = IOServiceGetMatchingService(kIOMainPortDefault,
            IORegistryEntryIDMatching(device.registryID));
        if (!service) return;
        NSDictionary *stats = CFBridgingRelease(IORegistryEntryCreateCFProperty(service,
            CFSTR("PerformanceStatistics"), kCFAllocatorDefault, 0));
        IOObjectRelease(service);
        if (![stats isKindOfClass:NSDictionary.class]) return;
        NSNumber *busy = stats[@"Device Utilization %"];
        NSNumber *memory = stats[@"In use system memory"];
        if ([busy isKindOfClass:NSNumber.class] && CFGetTypeID((__bridge CFTypeRef)busy) == CFNumberGetTypeID())
            *usage = busy.doubleValue;
        if ([memory isKindOfClass:NSNumber.class] && CFGetTypeID((__bridge CFTypeRef)memory) == CFNumberGetTypeID())
            *bytes = memory.doubleValue;
    }
}
