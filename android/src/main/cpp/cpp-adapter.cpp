#include <jni.h>

// Nitrogen generates the HybridObject registration and JSI bindings under
// nitrogen/generated. This translation unit anchors the package's native
// library; Rust C ABI linkage is added with the Android Rust artifact build.
extern "C" JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM* vm, void*) {
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) {
    return JNI_ERR;
  }
  return JNI_VERSION_1_6;
}
