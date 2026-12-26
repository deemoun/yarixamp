package com.deemoun.yarixamp

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.*
import android.graphics.Bitmap
import android.view.View
import android.widget.RemoteViews

class PlayerWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        manager.updateAppWidget(ids, latest ?: views(context))
    }

    companion object {
        private var latest: RemoteViews? = null

        internal fun views(context: Context, title: String = "YarixAmp", cover: Bitmap? = null,
                           playing: Boolean = false, live: Boolean = false, subtitle: String? = null): RemoteViews {
            val open = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP), PendingIntent.FLAG_IMMUTABLE)
            fun control(key: String): PendingIntent {
                val intent = Intent(context, PlaybackService::class.java).setAction(key)
                return if (key == "WidgetPlay") PendingIntent.getForegroundService(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
                else PendingIntent.getService(context, 0, intent, PendingIntent.FLAG_IMMUTABLE)
            }
            return RemoteViews(context.packageName, R.layout.player_widget).apply {
                setTextViewText(R.id.now_playing, title.take(180))
                setTextViewText(R.id.artist, subtitle?.take(180) ?: "Local playback")
                setOnClickPendingIntent(R.id.artist, open)
                setOnClickPendingIntent(R.id.now_playing, open)
                setOnClickPendingIntent(R.id.art, open)
                if (cover == null) setImageViewResource(R.id.art, R.drawable.yarixamp)
                else setImageViewBitmap(R.id.art, cover)
                setImageViewResource(R.id.play_pause, if (playing) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play)
                setContentDescription(R.id.play_pause, context.getString(if (playing) R.string.pause else R.string.play))
                setOnClickPendingIntent(R.id.play_pause, control(if (playing) "Pause" else "WidgetPlay"))
                setOnClickPendingIntent(R.id.previous, control("Previous"))
                setOnClickPendingIntent(R.id.next, control("Next"))
                for (id in intArrayOf(R.id.previous, R.id.next)) setViewVisibility(id, if (live || subtitle == null) View.INVISIBLE else View.VISIBLE)
            }
        }

        internal fun update(context: Context, title: String = "YarixAmp", cover: Bitmap? = null,
                            playing: Boolean = false, live: Boolean = false, subtitle: String? = null) {
            val views = views(context, title, cover, playing, live, subtitle)
            latest = views
            AppWidgetManager.getInstance(context).updateAppWidget(ComponentName(context, PlayerWidget::class.java), views)
        }
    }
}
