package io.github.felipeestreladev.eco

import java.net.InetSocketAddress
import java.net.Socket

/** The rules of what this app may talk to, and the one request it knows how to make. */
object Lan {
    const val PORT = 8090
    private val paths = Regex("/api/(status|test|volume\\?v=(\\d{1,2}|100)|sound\\?on=[01])")

    private fun octets(ip: String): List<Int>? {
        val parts = ip.split('.')
        if (parts.size != 4) return null
        return parts.map {
            // "010" could be read as octal somewhere else.
            if (it.length !in 1..3 || !it.all { c -> c in '0'..'9' } || (it.length > 1 && it[0] == '0')) return null
            it.toInt().also { n -> if (n > 255) return null }
        }
    }

    fun isPrivate(ip: String): Boolean {
        val (a, b) = octets(ip) ?: return false
        return a == 10 || (a == 172 && b in 16..31) || (a == 192 && b == 168)
    }

    fun isAllowedPath(path: String) = paths.matches(path)

    /** Every other address in the /24 of [ip]. */
    fun neighbours(ip: String): List<String> {
        if (!isPrivate(ip)) return emptyList()
        val prefix = ip.substringBeforeLast('.')
        return (1..254).map { "$prefix.$it" } - ip
    }

    /** The body of a 200 answer, or null. */
    fun body(response: String): String? {
        val split = response.indexOf("\r\n\r\n")
        if (split < 0 || !Regex("HTTP/1\\.\\d 200 .*").matches(response.substringBefore("\r\n"))) return null
        return response.substring(split + 4)
    }

    /**
     * A raw socket instead of HttpURLConnection: the server reads the request with a single
     * read(), so it must leave in a single write, and cleartext stays forbidden everywhere else.
     */
    fun exchange(socket: Socket, ip: String, path: String, connectMs: Int, readMs: Int, port: Int = PORT): String? =
        socket.use {
            it.connect(InetSocketAddress(ip, port), connectMs)
            it.soTimeout = readMs
            it.tcpNoDelay = true
            val method = if (path == "/api/status") "GET" else "POST"
            it.getOutputStream().write(
                "$method $path HTTP/1.1\r\nHost: $ip:$port\r\nX-Caixa: 1\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".toByteArray()
            )
            val deadline = System.nanoTime() + readMs * 1_000_000L
            val input = it.getInputStream()
            val answer = ByteArray(8192)
            var size = 0
            while (size < answer.size) {
                val n = input.read(answer, size, answer.size - size)
                if (n < 0) break
                size += n
                if (System.nanoTime() > deadline) return null
            }
            body(String(answer, 0, size, Charsets.UTF_8))
        }
}
