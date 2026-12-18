import java.io.InputStream;
import java.nio.ByteBuffer;
import java.security.KeyStore;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.SSLEngineResult;
import javax.net.ssl.TrustManagerFactory;

public class SslEnginePair {
    static SSLContext context() throws Exception {
        return context("/cipher-order.p12");
    }

    static SSLContext context(String resource) throws Exception {
        char[] password = "javawc-fixture".toCharArray();
        KeyStore keys = KeyStore.getInstance("PKCS12");
        try (InputStream input = SslEnginePair.class.getResourceAsStream(resource)) {
            keys.load(input, password);
        }
        KeyManagerFactory managers = KeyManagerFactory.getInstance("SunX509");
        managers.init(keys, password);
        TrustManagerFactory trust = TrustManagerFactory.getInstance("PKIX");
        trust.init(keys);
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(managers.getKeyManagers(), trust.getTrustManagers(), null);
        return context;
    }

    static boolean step(SSLEngine engine, ByteBuffer incoming, ByteBuffer outgoing, ByteBuffer app)
            throws Exception {
        SSLEngineResult.HandshakeStatus status = engine.getHandshakeStatus();
        if (status == SSLEngineResult.HandshakeStatus.NEED_TASK) {
            Runnable task;
            while ((task = engine.getDelegatedTask()) != null) {
                task.run();
            }
            return true;
        }
        if (status == SSLEngineResult.HandshakeStatus.NEED_WRAP) {
            outgoing.compact();
            SSLEngineResult result = engine.wrap(ByteBuffer.allocate(0), outgoing);
            outgoing.flip();
            return result.bytesProduced() != 0 || result.getHandshakeStatus() != status;
        }
        if ((status == SSLEngineResult.HandshakeStatus.NEED_UNWRAP && incoming.hasRemaining())
                || status.name().equals("NEED_UNWRAP_AGAIN")) {
            SSLEngineResult result = engine.unwrap(incoming, app);
            app.clear();
            return result.bytesConsumed() != 0 || result.getHandshakeStatus() != status;
        }
        return false;
    }
}
