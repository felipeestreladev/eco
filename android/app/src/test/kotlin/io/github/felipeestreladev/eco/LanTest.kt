package io.github.felipeestreladev.eco

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import kotlin.concurrent.thread

class LanTest {
    @Test
    fun acceptsOnlyPrivateIpv4() {
        for (ip in listOf("10.0.0.1", "172.16.0.1", "172.31.255.254", "192.168.1.18")) assertTrue(ip, Lan.isPrivate(ip))
        for (ip in listOf(
            "", "8.8.8.8", "127.0.0.1", "172.15.0.1", "172.32.0.1", "192.169.1.1", "100.64.0.1", "192.168.1", "192.168.1.256",
            "192.168.1.1.1", "192.168.01.1", "192.168.1.-1", "192.168.1.1:80", "192.168.1.1@evil.com", " 192.168.1.1", "eco.local",
            "192.168.1.١", "::1",
        )) assertFalse(ip, Lan.isPrivate(ip))
    }

    @Test
    fun acceptsOnlyTheKnownPaths() {
        for (path in listOf("/api/status", "/api/test", "/api/volume?v=0", "/api/volume?v=100", "/api/sound?on=1"))
            assertTrue(path, Lan.isAllowedPath(path))
        for (path in listOf(
            "/", "/api/app?quit=1", "/api/volume?v=101", "/api/volume?v=-1", "/api/volume", "/api/sound?on=2",
            "/api/status\r\nX: 1", "/api/status\n", "/api/status?x",
        )) assertFalse(path, Lan.isAllowedPath(path))
    }

    @Test
    fun scansTheRestOfTheSubnet() {
        val hosts = Lan.neighbours("192.168.1.35")
        assertEquals(253, hosts.size)
        assertFalse("192.168.1.35" in hosts)
        assertEquals(listOf("192.168.1.1", "192.168.1.254"), listOf(hosts.first(), hosts.last()))
        assertTrue(Lan.neighbours("100.100.1.2").isEmpty())
    }

    @Test
    fun readsOnlySuccessfulAnswers() {
        assertEquals("{}", Lan.body("HTTP/1.1 200 OK\r\nA: b\r\n\r\n{}"))
        assertNull(Lan.body("HTTP/1.1 404 Not Found\r\n\r\nnot found"))
        assertNull(Lan.body("HTTP/1.1 200 OK\r\n"))
        assertNull(Lan.body(""))
    }

    @Test
    fun sendsTheWholeRequestAtOnce() {
        ServerSocket(0, 1, InetAddress.getLoopbackAddress()).use { server ->
            var request = ""
            val peer = thread {
                server.accept().use {
                    val buffer = ByteArray(4096)
                    request = String(buffer, 0, it.getInputStream().read(buffer))
                    it.getOutputStream().write("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"on\":true}".toByteArray())
                }
            }
            val answer = Lan.exchange(Socket(), "127.0.0.1", "/api/sound?on=1", 1000, 1000, server.localPort)
            peer.join()
            assertEquals("{\"on\":true}", answer)
            assertTrue(request, request.startsWith("POST /api/sound?on=1 HTTP/1.1\r\n"))
            assertTrue(request, request.contains("\r\nX-Caixa: 1\r\n") && request.endsWith("\r\n\r\n"))
        }
    }
}
