package com.margelo.nitro.gaussianexpo

import android.graphics.SurfaceTexture
import android.os.Handler
import android.os.HandlerThread
import android.view.Choreographer
import android.view.Surface

/** Draws one view on its own thread, so sorting and uploading splats never block the UI. */
internal class RenderThread(
  private val onReady: () -> Unit,
  private val onError: (Throwable) -> Unit,
) {
  private val thread = HandlerThread("GaussianView").apply { start() }
  private val handler = Handler(thread.looper)

  // Everything below is only used on `thread`.
  private var view: EngineView? = null
  private var sceneId: Int? = null
  private var camera: Camera? = null
  private var background: Color? = null
  private var awaitingFirstFrame = false
  private var isActive = true
  private var isScheduled = false
  private val frame = Choreographer.FrameCallback { drawFrame() }

  fun attach(texture: SurfaceTexture, width: Int, height: Int) = handler.post {
    reporting {
      val surface = Surface(texture)
      try {
        view = EngineView(surface)
      } finally {
        surface.release()
      }
    }
    // One at a time, so that a bad camera or a released scene does not lose the view.
    reporting { view?.resize(width, height) }
    reporting { view?.setCamera(camera) }
    reporting { view?.setBackground(background) }
    showScene()
    schedule()
  }

  /** Stops drawing and then releases [texture], which must stay valid until the engine lets go. */
  fun detach(texture: SurfaceTexture) = handler.post {
    closeView()
    texture.release()
  }

  fun resize(width: Int, height: Int) = handler.post {
    reporting { view?.resize(width, height) }
  }

  fun update(sceneId: Int?, camera: Camera?, background: Color?) = handler.post {
    if (this.sceneId != sceneId) {
      this.sceneId = sceneId
      awaitingFirstFrame = sceneId != null
      showScene()
    }
    if (this.camera != camera) {
      this.camera = camera
      reporting { view?.setCamera(camera) }
    }
    if (this.background != background) {
      this.background = background
      reporting { view?.setBackground(background) }
    }
  }

  fun setActive(active: Boolean) = handler.post {
    isActive = active
    schedule()
  }

  fun shutDown() {
    handler.post(::closeView)
    thread.quitSafely()
  }

  private fun showScene() = reporting {
    try {
      view?.setScene(sceneId)
    } catch (error: IllegalStateException) {
      awaitingFirstFrame = false
      throw error
    }
  }

  private fun schedule() {
    if (isActive && view != null && !isScheduled) {
      isScheduled = true
      Choreographer.getInstance().postFrameCallback(frame)
    }
  }

  private fun drawFrame() {
    isScheduled = false
    val current = view ?: return
    try {
      if (current.render() && awaitingFirstFrame) {
        awaitingFirstFrame = false
        onReady()
      }
    } catch (error: IllegalStateException) {
      // The engine has already tried a new surface. It stays blank until the scene changes.
      onError(error)
    }
    schedule()
  }

  private fun closeView() {
    view?.close()
    view = null
  }

  private inline fun reporting(block: () -> Unit) {
    try {
      block()
    } catch (error: IllegalStateException) {
      onError(error)
    }
  }
}
