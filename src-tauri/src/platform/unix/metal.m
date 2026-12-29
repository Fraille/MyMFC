#import <Metal/Metal.h>
#import "smc/GPUTemperature.h"
#include <math.h>

// Query the same default GPU as MFCMetalMiner. No command queues or GPU work.
double mymfc_metal_temperature(void) {
    @autoreleasepool {
        id<MTLDevice> device = MTLCreateSystemDefaultDevice();
        if (!device || !device.hasUnifiedMemory) return NAN;
        return mfcReadGPUTemperature();
    }
}
