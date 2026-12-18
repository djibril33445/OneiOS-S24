package com.fahadali.oneos.ui

import android.annotation.SuppressLint
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.animation.PathInterpolator

/**
 * Shared motion for the whole app: a spring-like press scale on every tappable card, row and tile, and a short
 * staggered fade-and-rise when a screen's cards first appear. Pure View animation (no new dependency); it is
 * skipped when the user turned animations off in system settings.
 */
internal object Motion {
    private val EMPHASIZED = PathInterpolator(0.2f, 0f, 0f, 1f)
    private const val PRESS_SCALE = 0.97f
    private const val PRESS_MS = 110L
    private const val RELEASE_MS = 260L
    private const val ENTER_MS = 380L
    private const val STAGGER_MS = 45L
    private const val RISE_DP = 14f

    private fun animationsOn(v: View): Boolean =
        android.provider.Settings.Global.getFloat(v.context.contentResolver, android.provider.Settings.Global.ANIMATOR_DURATION_SCALE, 1f) > 0f

    /** Scales [v] down a little while it is pressed and lets it spring back; never consumes the touch. */
    @SuppressLint("ClickableViewAccessibility")
    fun pressable(v: View) {
        v.setOnTouchListener { view, e ->
            if (!view.isEnabled || !animationsOn(view)) return@setOnTouchListener false
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN ->
                    view.animate().scaleX(PRESS_SCALE).scaleY(PRESS_SCALE).setDuration(PRESS_MS).setInterpolator(EMPHASIZED).start()
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL ->
                    view.animate().scaleX(1f).scaleY(1f).setDuration(RELEASE_MS).setInterpolator(EMPHASIZED).start()
            }
            false
        }
    }

    /** Fades [v] in while it rises a few dp, after [index] * 45 ms. Run it once, when the view is first added. */
    fun enter(v: View, index: Int) {
        if (!animationsOn(v)) return
        val rise = RISE_DP * v.resources.displayMetrics.density
        v.alpha = 0f
        v.translationY = rise
        v.animate().alpha(1f).translationY(0f)
            .setStartDelay(index.coerceAtMost(8) * STAGGER_MS)
            .setDuration(ENTER_MS).setInterpolator(EMPHASIZED).start()
    }

    /** [enter] for each child of [parent], in order. */
    fun enterChildren(parent: ViewGroup) {
        for (i in 0 until parent.childCount) enter(parent.getChildAt(i), i)
    }
}
