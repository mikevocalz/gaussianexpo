package com.margelo.nitro.gaussianexpo

import android.view.Surface
import androidx.annotation.Keep

/**
 * The engine's view for one [Surface]. Use it from a single thread.
 *
 * Calls throw [IllegalStateException] with the engine's message when they fail.
 */
@Keep
internal class EngineView(surface: Surface) : AutoCloseable {
  private var handle = nativeCreate(surface)

  fun resize(width: Int, height: Int) = nativeResize(handle, width, height)

  /** Shows a scene. Null clears the view. */
  fun setScene(id: Int?) = nativeSetScene(handle, id ?: 0)

  /** Frames the whole scene if [camera] is null. */
  fun setCamera(camera: Camera?) = nativeSetCamera(
    handle,
    camera?.run {
      doubleArrayOf(position.x, position.y, position.z, target.x, target.y, target.z, verticalFov, near, far)
        .map(Double::toFloat)
        .toFloatArray()
    },
  )

  /** Draws a frame if anything changed. Returns whether one was presented. */
  fun render(): Boolean = nativeRender(handle) == FRAME_PRESENTED

  override fun close() {
    if (handle != 0L) nativeDestroy(handle)
    handle = 0L
  }

  private companion object {
    const val FRAME_PRESENTED = 0

    @JvmStatic external fun nativeCreate(surface: Surface): Long

    @JvmStatic external fun nativeDestroy(handle: Long)

    @JvmStatic external fun nativeResize(handle: Long, width: Int, height: Int)

    @JvmStatic external fun nativeSetScene(handle: Long, scene: Int)

    @JvmStatic external fun nativeSetCamera(handle: Long, camera: FloatArray?)

    @JvmStatic external fun nativeRender(handle: Long): Int
  }
}
