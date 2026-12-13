// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Minimal Android integration sample. Copy the generated Kotlin
// bindings into the app source set and the .so files into jniLibs/
// (see README.md). This file intentionally contains no astrology
// logic: it only builds JSON and calls the shared engine facade.

package com.example.jyotishsample

import android.content.Context
import java.io.File
import uniffi.jyotish_ffi.JyotishEngine

class JyotishRepository(context: Context) {
    private val engine: JyotishEngine

    init {
        val epheDir = File(context.filesDir, "ephe")
        if (!epheDir.exists()) {
            epheDir.mkdirs()
            copyEpheAssets(context, epheDir)
        }
        engine = JyotishEngine(epheDir.absolutePath, "Lahiri", "Mean")
    }

    fun chartFull(requestJson: String): String = engine.chartFull(requestJson)

    fun dasha(requestJson: String): String = engine.dasha(requestJson)

    fun panchanga(requestJson: String): String = engine.panchanga(requestJson)

    fun dispatch(endpoint: String, requestJson: String): String =
        engine.dispatch(endpoint, requestJson)

    fun endpoints(): List<String> = engine.endpoints()

    private fun copyEpheAssets(context: Context, target: File) {
        // Ship the 1800–2399 subset (sepl_18.se1, semo_18.se1) or the
        // full ephe/ set under app/src/main/assets/ephe/.
        val assets = context.assets.list("ephe").orEmpty()
        for (name in assets) {
            context.assets.open("ephe/$name").use { input ->
                File(target, name).outputStream().use { output -> input.copyTo(output) }
            }
        }
    }
}
