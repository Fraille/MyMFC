#import <Foundation/Foundation.h>
#include <dlfcn.h>

// Optional, undocumented system interface. Resolve only the small read-only subset
// we need. Keep one subscription for a session and never request privileged access.
typedef CFDictionaryRef (*CopyGroup)(CFStringRef, CFStringRef, uint64_t, uint64_t, uint64_t);
typedef CFTypeRef (*Subscribe)(void *, CFMutableDictionaryRef, CFMutableDictionaryRef *, uint64_t, CFTypeRef);
typedef CFDictionaryRef (*Samples)(CFTypeRef, CFMutableDictionaryRef, CFTypeRef);
typedef CFStringRef (*Label)(CFDictionaryRef);
typedef int64_t (*Counter)(CFDictionaryRef, int32_t);

typedef struct {
    void *library;
    CFTypeRef subscription;
    CFMutableDictionaryRef channels;
    Samples samples;
    Label name, unit;
    Counter counter;
} EnergySource;

void mymfc_energy_close(EnergySource *s) {
    if (s->subscription) CFRelease(s->subscription);
    if (s->channels) CFRelease(s->channels);
    if (s->library) dlclose(s->library);
    free(s);
}

EnergySource *mymfc_energy_open(void) {
    @autoreleasepool {
        EnergySource *s = calloc(1, sizeof(*s));
        if (!s) return NULL;
        void *lib = s->library = dlopen("/usr/lib/libIOReport.dylib", RTLD_LOCAL | RTLD_NOW);
        if (!lib) { free(s); return NULL; }
        CopyGroup copy = (CopyGroup)dlsym(lib, "IOReportCopyChannelsInGroup");
        Subscribe subscribe = (Subscribe)dlsym(lib, "IOReportCreateSubscription");
        s->samples = (Samples)dlsym(lib, "IOReportCreateSamples");
        s->name = (Label)dlsym(lib, "IOReportChannelGetChannelName");
        s->unit = (Label)dlsym(lib, "IOReportChannelGetUnitLabel");
        s->counter = (Counter)dlsym(lib, "IOReportSimpleGetIntegerValue");
        if (copy && subscribe && s->samples && s->name && s->unit && s->counter) {
            CFDictionaryRef source = copy(CFSTR("Energy Model"), NULL, 0, 0, 0);
            if (source) {
                CFMutableDictionaryRef requested = CFDictionaryCreateMutableCopy(NULL, 0, source);
                CFRelease(source);
                if (requested) {
                    s->subscription = subscribe(NULL, requested, &s->channels, 0, NULL);
                    CFRelease(requested);
                    if (s->subscription && s->channels) return s;
                }
            }
        }
        mymfc_energy_close(s);
        return NULL;
    }
}

void mymfc_energy_read(EnergySource *s, double *cpu, double *gpu) {
    @autoreleasepool {
        NSDictionary *snapshot = CFBridgingRelease(s->samples(s->subscription, s->channels, NULL));
        if (![snapshot isKindOfClass:NSDictionary.class]) return;
        NSArray *channels = snapshot[@"IOReportChannels"];
        if (![channels isKindOfClass:NSArray.class]) return;
        BOOL seenCPU = NO, seenGPU = NO;
        for (NSDictionary *entry in channels) {
            if (![entry isKindOfClass:NSDictionary.class]) continue;
            CFDictionaryRef ch = (__bridge CFDictionaryRef)entry;
            NSString *name = (__bridge NSString *)s->name(ch);
            if (![name isKindOfClass:NSString.class]) continue;
            BOOL isCPU = [name isEqualToString:@"CPU Energy"];
            if (!isCPU && ![name isEqualToString:@"GPU Energy"]) continue;
            BOOL *seen = isCPU ? &seenCPU : &seenGPU;
            double *output = isCPU ? cpu : gpu;
            if (*seen) { *output = NAN; continue; }
            *seen = YES;
            NSString *unit = (__bridge NSString *)s->unit(ch);
            if (![unit isKindOfClass:NSString.class]) continue;
            double scale = [unit isEqualToString:@"mJ"] ? 1e-3 :
                ([unit isEqualToString:@"uJ"] || [unit isEqualToString:@"µJ"]) ? 1e-6 :
                [unit isEqualToString:@"nJ"] ? 1e-9 : NAN;
            int64_t value = s->counter(ch, 0);
            if (value >= 0) *output = value * scale;
        }
    }
}
