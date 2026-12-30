package com.margelo.nitro.gaussianexpo

import android.graphics.SurfaceTexture
import android.view.TextureView
import androidx.annotation.Keep
import com.facebook.proguard.annotations.DoNotStrip
import com.facebook.react.bridge.LifecycleEventListener
import com.facebook.react.uimanager.ThemedReactContext
import com.margelo.nitro.core.Callback
import com.margelo.nitro.core.invoke

@Keep
@DoNotStrip
class HybridNativeGaussianView(
  private val context: ThemedReactContext,
) : HybridNativeGaussianViewSpec(), TextureView.SurfaceTextureListener, LifecycleEventListener {
  companion object : HybridNativeGaussianViewSpec.Companion {}

  private val renderThread = RenderThread(
    onReady = { onReady?.invoke() },
    onError = { error -> onError?.invoke(error) },
  )

  // A TextureView, unlike a SurfaceView, blends with the React Native views around it.
  override val view: TextureView = TextureView(context).also {
    it.isOpaque = false
    it.surfaceTextureListener = this
  }

  override var sceneId: Double? = null
  override var camera: Camera? = null
  override var background: Color? = null

  @Volatile
  override var onReady: Callback<() -> Unit>? = null

  @Volatile
  override var onError: Callback<(error: Throwable) -> Unit>? = null

  init {
    context.addLifecycleEventListener(this)
  }

  override fun afterUpdate() {
    renderThread.update(sceneId?.toInt(), camera, background)
  }

  override fun onDropView() {
    context.removeLifecycleEventListener(this)
    renderThread.shutDown()
  }

  override fun onSurfaceTextureAvailable(texture: SurfaceTexture, width: Int, height: Int) {
    renderThread.attach(texture, width, height)
  }

  override fun onSurfaceTextureSizeChanged(texture: SurfaceTexture, width: Int, height: Int) {
    renderThread.resize(width, height)
  }

  // False keeps the texture alive until the render thread has released it. After
  // `onDropView` that thread is gone, so the system releases the texture instead.
  override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean = !renderThread.detach(texture)

  override fun onSurfaceTextureUpdated(texture: SurfaceTexture) = Unit

  override fun onHostResume() {
    renderThread.setActive(true)
  }

  override fun onHostPause() {
    renderThread.setActive(false)
  }

  override fun onHostDestroy() = Unit
}
