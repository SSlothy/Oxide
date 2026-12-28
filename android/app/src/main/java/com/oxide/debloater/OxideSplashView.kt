package com.oxide.debloater

import android.animation.Animator
import android.animation.AnimatorListenerAdapter
import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.Typeface
import android.util.Log
import android.view.View
import android.view.animation.LinearInterpolator
import android.view.animation.PathInterpolator
import androidx.core.content.res.ResourcesCompat
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Native vector cold-start splash screen for OXIDE (v2 — Arcs Converge & Rotate).
 *
 * Timeline (~1050ms total, exponential ease-out cubic-bezier(0.16, 1, 0.3, 1)):
 *   1. 0–520ms:   Two bold split arcs glide together along the -45° / 135° axis
 *                 while rotating -65° -> 0° and scaling 0.84 -> 1.00.
 *   2. 480–820ms: Uppercase "OXIDE" in Geist Bold fades in and glides up 8dp.
 *   3. Hold until 1050ms, then notify listener for smooth transition to the main UI.
 */
class OxideSplashView(
    context: Context,
    private val onSequenceComplete: () -> Unit,
) : View(context) {

    companion object {
        private const val TRACE_TAG = "StartupTrace"
        private const val WORDMARK = "OXIDE"
        private const val TOTAL_DURATION_MS = 1050L
        private const val ARC_DURATION_MS = 520f
        private const val ARC_FADE_MS = 180f
        private const val TEXT_START_MS = 480f
        private const val TEXT_DURATION_MS = 340f
    }

    private val density = context.resources.displayMetrics.density
    private val easeOutExpo = PathInterpolator(0.16f, 1f, 0.3f, 1f)

    private val ringPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.BUTT
    }

    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
        typeface = loadGeistBold(context)
        textSize = 20f * density
        letterSpacing = 0.36f
    }

    private val arcBounds = RectF()
    private var elapsedMs = 0f
    private var animator: ValueAnimator? = null
    private var sequenceFinished = false

    init {
        setBackgroundColor(Color.BLACK)
        isClickable = false
        isFocusable = false
    }

    private fun loadGeistBold(context: Context): Typeface {
        return try {
            ResourcesCompat.getFont(context, R.font.geist_bold)
                ?: ResourcesCompat.getFont(context, R.font.geist_semibold)
                ?: Typeface.create("sans-serif-medium", Typeface.BOLD)
        } catch (e: Throwable) {
            Log.w(TRACE_TAG, "Failed to load R.font.geist_bold, using fallback: ${e.message}")
            Typeface.create("sans-serif-medium", Typeface.BOLD)
        }
    }

    fun startAnimation() {
        if (animator != null || sequenceFinished) return
        Log.i(TRACE_TAG, "OxideSplashView animation start (${TOTAL_DURATION_MS}ms)")
        animator = ValueAnimator.ofFloat(0f, TOTAL_DURATION_MS.toFloat()).apply {
            duration = TOTAL_DURATION_MS
            interpolator = LinearInterpolator()
            addUpdateListener { anim ->
                elapsedMs = anim.animatedValue as Float
                invalidate()
            }
            addListener(object : AnimatorListenerAdapter() {
                private var cancelled = false

                override fun onAnimationCancel(animation: Animator) {
                    cancelled = true
                }

                override fun onAnimationEnd(animation: Animator) {
                    if (!cancelled && !sequenceFinished) {
                        sequenceFinished = true
                        elapsedMs = TOTAL_DURATION_MS.toFloat()
                        invalidate()
                        Log.i(TRACE_TAG, "OxideSplashView sequence complete")
                        onSequenceComplete()
                    }
                }
            })
            start()
        }
    }

    fun cancel() {
        animator?.cancel()
        animator = null
    }

    override fun onDetachedFromWindow() {
        cancel()
        super.onDetachedFromWindow()
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(Color.BLACK)

        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 0f || h <= 0f) return

        val ringRadius = (min(w, h) * 0.145f).coerceIn(52f * density, 66f * density)
        val strokeW = ringRadius * 0.32f
        val cx = w * 0.5f
        val cy = h * 0.455f
        val t = elapsedMs

        // Phase 1 (0–520ms): two bold split arcs converge along -45°/135° while rotating -65° -> 0°
        val p1 = easeOutExpo.getInterpolation((t / ARC_DURATION_MS).coerceIn(0f, 1f))
        val slide = (1f - p1) * (ringRadius * 0.52f)
        val rot = (1f - p1) * -65f
        val scale = 0.84f + p1 * 0.16f
        val arcAlpha = ((t / ARC_FADE_MS).coerceIn(0f, 1f) * 255f).roundToInt().coerceIn(0, 255)

        ringPaint.strokeWidth = strokeW
        ringPaint.alpha = arcAlpha
        arcBounds.set(-ringRadius, -ringRadius, ringRadius, ringRadius)

        canvas.save()
        canvas.translate(cx, cy)
        canvas.rotate(rot)
        canvas.scale(scale, scale)

        // Bottom-right arc (-40° to 130°, sweep 170°)
        canvas.save()
        canvas.translate(slide, slide)
        canvas.drawArc(arcBounds, -40f, 170f, false, ringPaint)
        canvas.restore()

        // Top-left arc (140° to 310°, sweep 170°)
        canvas.save()
        canvas.translate(-slide, -slide)
        canvas.drawArc(arcBounds, 140f, 170f, false, ringPaint)
        canvas.restore()

        canvas.restore()

        // Phase 2 (480–820ms): uppercase "OXIDE" fades in and glides up 8dp
        if (t > TEXT_START_MS) {
            val p2 = easeOutExpo.getInterpolation(
                ((t - TEXT_START_MS) / TEXT_DURATION_MS).coerceIn(0f, 1f)
            )
            val dy = (1f - p2) * (8f * density)
            textPaint.textSize = (ringRadius * 0.38f).coerceIn(20f * density, 25f * density)
            textPaint.alpha = (p2 * 255f).roundToInt().coerceIn(0, 255)
            val baselineY = cy + ringRadius + strokeW * 0.5f + ringRadius * 0.58f
            canvas.drawText(WORDMARK, cx, baselineY + dy, textPaint)
            textPaint.alpha = 255
        }
    }
}
