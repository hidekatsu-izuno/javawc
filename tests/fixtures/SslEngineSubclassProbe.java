import java.nio.ByteBuffer;
import java.lang.reflect.Constructor;
import java.lang.reflect.Method;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.SSLEngineResult;
import javax.net.ssl.SSLEngineResult.HandshakeStatus;
import javax.net.ssl.SSLEngineResult.Status;
import javax.net.ssl.SSLSession;

public class SslEngineSubclassProbe {
    private static final class Engine extends SSLEngine {
        public SSLEngineResult wrap(ByteBuffer[] sources, int offset, int length, ByteBuffer target) {
            return new SSLEngineResult(Status.OK, HandshakeStatus.FINISHED, length, target.remaining());
        }

        public SSLEngineResult unwrap(ByteBuffer source, ByteBuffer[] targets, int offset, int length) {
            return new SSLEngineResult(Status.OK, HandshakeStatus.NOT_HANDSHAKING, source.remaining(), length);
        }

        public void beginHandshake() {}
        public void closeInbound() {}
        public void closeOutbound() {}
        public Runnable getDelegatedTask() { return null; }
        public String[] getEnabledCipherSuites() { return null; }
        public String[] getEnabledProtocols() { return null; }
        public boolean getEnableSessionCreation() { return false; }
        public HandshakeStatus getHandshakeStatus() { return HandshakeStatus.NOT_HANDSHAKING; }
        public boolean getNeedClientAuth() { return false; }
        public SSLSession getSession() { return null; }
        public String[] getSupportedCipherSuites() { return null; }
        public String[] getSupportedProtocols() { return null; }
        public boolean getUseClientMode() { return false; }
        public boolean getWantClientAuth() { return false; }
        public boolean isInboundDone() { return false; }
        public boolean isOutboundDone() { return false; }
        public void setEnabledCipherSuites(String[] suites) {}
        public void setEnabledProtocols(String[] protocols) {}
        public void setEnableSessionCreation(boolean enabled) {}
        public void setNeedClientAuth(boolean needs) {}
        public void setUseClientMode(boolean useClientMode) {}
        public void setWantClientAuth(boolean wants) {}
    }

    private static void print(String label, SSLEngineResult result) {
        System.out.println(label + "=" + result.getStatus() + "," + result.getHandshakeStatus() +
                "," + result.bytesConsumed() + "," + result.bytesProduced());
    }

    public static void main(String[] args) throws Exception {
        SSLEngine engine = new Engine();
        ByteBuffer buffer = ByteBuffer.allocate(4);
        SSLEngineResult basic = engine.wrap(buffer, buffer);
        print("single-wrap", basic);
        print("vector-wrap", engine.wrap(new ByteBuffer[] {buffer, buffer}, buffer));
        print("single-unwrap", engine.unwrap(buffer, buffer));
        print("vector-unwrap", engine.unwrap(buffer, new ByteBuffer[] {buffer, buffer}));
        try {
            new SSLEngineResult(Status.OK, HandshakeStatus.NOT_HANDSHAKING, -1, 0);
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid=" + expected.getMessage());
        }
        System.out.println("description=" + basic.toString().replace('\n', '|'));
        try {
            Method sequence = SSLEngineResult.class.getMethod("sequenceNumber");
            Constructor<SSLEngineResult> constructor = SSLEngineResult.class.getConstructor(
                Status.class, HandshakeStatus.class, int.class, int.class, long.class);
            SSLEngineResult sequenced = constructor.newInstance(Status.CLOSED, HandshakeStatus.NEED_WRAP, 1, 2, -2L);
            System.out.println("sequence=" + sequence.invoke(basic) + "," + sequence.invoke(sequenced));
            System.out.println("sequence-description=" + sequenced.toString().replace('\n', '|'));
        } catch (NoSuchMethodException expected) {
            System.out.println("sequence=absent");
        }
    }
}
