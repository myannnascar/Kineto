#include "bindings/bindings.h"

extern "C" void kineto_swift_register(void);

int main(int argc, char * argv[]) {
	kineto_swift_register();
	ffi::start_app();
	return 0;
}
