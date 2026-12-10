import java.nio.ByteBuffer;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.SSLEngineResult;
import javax.net.ssl.SSLException;

public class SslEngineVectorProbe {
    private static void handshake(SSLEngine client, SSLEngine server) throws Exception {
        client.beginHandshake();
        server.beginHandshake();
        ByteBuffer toClient = ByteBuffer.allocate(65536);
        ByteBuffer toServer = ByteBuffer.allocate(65536);
        ByteBuffer clientApp = ByteBuffer.allocate(65536);
        ByteBuffer serverApp = ByteBuffer.allocate(65536);
        toClient.flip();
        toServer.flip();
        for (int i = 0; i < 128; i++) {
            boolean progressed = SslCipherOrderProbe.step(client, toClient, toServer, clientApp)
                | SslCipherOrderProbe.step(server, toServer, toClient, serverApp);
            if (client.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING &&
                server.getHandshakeStatus() == SSLEngineResult.HandshakeStatus.NOT_HANDSHAKING) {
                return;
            }
            if (!progressed) throw new AssertionError("handshake made no progress");
        }
        throw new AssertionError("handshake did not finish");
    }

    public static void main(String[] args) throws Exception {
        SSLContext context = SslCipherOrderProbe.context();
        SSLEngine client = context.createSSLEngine();
        SSLEngine server = context.createSSLEngine();
        client.setUseClientMode(true);
        server.setUseClientMode(false);
        client.setEnabledProtocols(new String[] {"TLSv1.2"});
        server.setEnabledProtocols(new String[] {"TLSv1.2"});
        client.setEnabledCipherSuites(new String[] {"TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256"});
        server.setEnabledCipherSuites(new String[] {"TLS_ECDHE_RSA_WITH_AES_128_GCM_SHA256"});
        handshake(client, server);

        ByteBuffer first = ByteBuffer.wrap(new byte[] {0, 11, 12}, 1, 2);
        ByteBuffer second = ByteBuffer.allocateDirect(3);
        second.put(new byte[] {21, 22, 23});
        second.flip();
        ByteBuffer[] sources = {null, first, second, null};
        SSLEngineResult overflow = client.wrap(sources, 1, 2, ByteBuffer.allocate(1));
        System.out.println("overflow=" + overflow.getStatus() + "," + overflow.bytesConsumed() +
            "," + first.position() + "," + second.position());
        ByteBuffer wire = ByteBuffer.allocate(32768);
        wire.position(2);
        SSLEngineResult wrapped = client.wrap(sources, 1, 2, wire);
        System.out.println("wrap=" + wrapped.getStatus() + "," + wrapped.bytesConsumed() +
            "," + (wrapped.bytesProduced() == wire.position() - 2) +
            "," + first.position() + "," + second.position());
        wire.flip();
        wire.position(2);
        ByteBuffer left = ByteBuffer.allocateDirect(3);
        left.position(1);
        ByteBuffer right = ByteBuffer.allocate(32768);
        SSLEngineResult unwrapped = server.unwrap(wire, new ByteBuffer[] {left, right});
        System.out.println("unwrap=" + unwrapped.getStatus() + "," + unwrapped.bytesProduced() +
            "," + (unwrapped.bytesConsumed() == wrapped.bytesProduced()) +
            "," + left.position() + "," + right.position());
        System.out.println("scattered=" + left.get(1) + "," + left.get(2) + "," +
            right.get(0) + "," + right.get(1) + "," + right.get(2));
        SSLEngineResult underflow = server.unwrap(wire, new ByteBuffer[] {left, right});
        System.out.println("underflow=" + underflow.getStatus() + "," + underflow.bytesConsumed() +
            "," + underflow.bytesProduced());

        ByteBuffer repeated = ByteBuffer.wrap(new byte[] {19, 27});
        ByteBuffer repeatedWire = ByteBuffer.allocate(32768);
        SSLEngineResult repeatedWrap = client.wrap(new ByteBuffer[] {repeated, repeated}, repeatedWire);
        repeatedWire.flip();
        ByteBuffer sink = ByteBuffer.allocate(32768);
        SSLEngineResult repeatedUnwrap = server.unwrap(repeatedWire, sink);
        System.out.println("repeated-input=" + repeatedWrap.bytesConsumed() + "," +
            repeatedUnwrap.bytesProduced() + "," + repeated.position());
        repeatedWire.clear();
        client.wrap(ByteBuffer.wrap(new byte[] {2, 3, 5, 7, 11}), repeatedWire);
        repeatedWire.flip();
        ByteBuffer duplicateTarget = ByteBuffer.allocate(3);
        try {
            server.unwrap(repeatedWire, new ByteBuffer[] {duplicateTarget, duplicateTarget});
        } catch (SSLException e) {
            System.out.println("repeated-output=" + e.getClass().getSimpleName() + "," + duplicateTarget.position());
        }

        try {
            client.wrap(sources, 3, 2, ByteBuffer.allocate(32768));
        } catch (IndexOutOfBoundsException e) {
            System.out.println("bounds=" + e.getClass().getSimpleName());
        }
        try {
            client.wrap(sources, 0, 2, ByteBuffer.allocate(32768));
        } catch (IllegalArgumentException e) {
            System.out.println("null-source=" + e.getClass().getSimpleName());
        }
        try {
            server.unwrap(wire, new ByteBuffer[] {left, right.asReadOnlyBuffer()});
        } catch (RuntimeException e) {
            System.out.println("read-only=" + e.getClass().getSimpleName());
        }
    }
}
