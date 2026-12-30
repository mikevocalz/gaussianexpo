#include <GaussianEngine/gaussian_engine.h>
#include <android/native_window_jni.h>
#include <jni.h>

namespace {

/// A view and the window that it draws into. The window must outlive the view.
struct WindowView {
  ANativeWindow* window;
  GaussianView* view;
};

void throwLastError(JNIEnv* env) {
  env->ThrowNew(env->FindClass("java/lang/IllegalStateException"), gaussian_last_error());
}

void check(JNIEnv* env, GaussianStatus status) {
  if (status != GaussianStatus_Ok) {
    throwLastError(env);
  }
}

GaussianView* view(jlong handle) {
  return reinterpret_cast<WindowView*>(handle)->view;
}

} // namespace

extern "C" {

JNIEXPORT jlong JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeCreate(JNIEnv* env, jclass, jobject surface) {
  ANativeWindow* window = ANativeWindow_fromSurface(env, surface);
  GaussianView* view = gaussian_view_create_android(window);
  if (view == nullptr) {
    if (window != nullptr) {
      ANativeWindow_release(window);
    }
    throwLastError(env);
    return 0;
  }
  return reinterpret_cast<jlong>(new WindowView{window, view});
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeDestroy(JNIEnv*, jclass, jlong handle) {
  auto* windowView = reinterpret_cast<WindowView*>(handle);
  gaussian_view_destroy(windowView->view);
  ANativeWindow_release(windowView->window);
  delete windowView;
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeResize(JNIEnv* env, jclass, jlong handle, jint width,
                                                                                   jint height) {
  check(env, gaussian_view_resize(view(handle), static_cast<uint32_t>(width), static_cast<uint32_t>(height)));
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeSetScene(JNIEnv* env, jclass, jlong handle, jint scene) {
  check(env, gaussian_view_set_scene(view(handle), static_cast<uint32_t>(scene)));
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeSetCamera(JNIEnv* env, jclass, jlong handle, jfloatArray values) {
  if (values == nullptr) {
    check(env, gaussian_view_set_camera(view(handle), nullptr));
    return;
  }
  jfloat v[12];
  env->GetFloatArrayRegion(values, 0, 12, v);
  if (env->ExceptionCheck()) {
    return;
  }
  const GaussianCamera camera{
      .eye = {v[0], v[1], v[2]},
      .target = {v[3], v[4], v[5]},
      .up = {v[6], v[7], v[8]},
      .vertical_fov = v[9],
      .near = v[10],
      .far = v[11],
  };
  check(env, gaussian_view_set_camera(view(handle), &camera));
}

JNIEXPORT void JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeSetBackground(JNIEnv* env, jclass, jlong handle, jfloat red,
                                                                                         jfloat green, jfloat blue, jfloat alpha) {
  check(env, gaussian_view_set_background(view(handle), red, green, blue, alpha));
}

JNIEXPORT jint JNICALL Java_com_margelo_nitro_gaussianexpo_EngineView_nativeRender(JNIEnv* env, jclass, jlong handle) {
  const GaussianFrame frame = gaussian_view_render(view(handle));
  if (frame == GaussianFrame_Failed) {
    throwLastError(env);
  }
  return static_cast<jint>(frame);
}

} // extern "C"
