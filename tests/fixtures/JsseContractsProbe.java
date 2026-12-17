import java.security.*;
import java.util.*;
import javax.net.ssl.*;

public class JsseContractsProbe {
    static final class Context extends SSLContextSpi {
        final SSLContext context;
        Context(SSLContext context) { this.context = context; }
        protected void engineInit(KeyManager[] k, TrustManager[] t, SecureRandom r) {}
        protected SSLSocketFactory engineGetSocketFactory() { return context.getSocketFactory(); }
        protected SSLServerSocketFactory engineGetServerSocketFactory() { return context.getServerSocketFactory(); }
        protected SSLEngine engineCreateSSLEngine() { return null; }
        protected SSLEngine engineCreateSSLEngine(String host, int port) { return null; }
        protected SSLSessionContext engineGetServerSessionContext() { return null; }
        protected SSLSessionContext engineGetClientSessionContext() { return null; }
        void check() {
            SSLParameters defaults = engineGetDefaultSSLParameters();
            SSLParameters all = engineGetSupportedSSLParameters();
            System.out.println(defaults.getProtocols().length > 0);
            System.out.println(defaults.getCipherSuites().length > 0);
            System.out.println(Arrays.equals(all.getCipherSuites(), context.getSocketFactory().getSupportedCipherSuites()));
        }
    }

    public static void main(String[] args) throws Exception {
        SSLContext ctx = SSLContext.getDefault();
        new Context(ctx).check();
        SSLPermission wildcard = new SSLPermission("*");
        SSLPermission permission = new SSLPermission("setHostnameVerifier","");
        System.out.println(wildcard.implies(permission) + ":" + permission.getName());
        System.out.println(StandardConstants.class.getField("SNI_HOST_NAME").getInt(null));
        List<KeyStore.Builder> values = new ArrayList<>();
        try { new KeyStoreBuilderParameters(values); }
        catch (IllegalArgumentException expected) { System.out.println("empty"); }
        values.add(null);
        KeyStoreBuilderParameters params = new KeyStoreBuilderParameters(values);
        values.clear();
        System.out.println(params.getParameters().size());
        try { params.getParameters().clear(); }
        catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
        try (SSLSocket socket = (SSLSocket)ctx.getSocketFactory().createSocket()) {
            HandshakeCompletedListener listener = event -> { throw new AssertionError(); };
            socket.addHandshakeCompletedListener(listener);
            socket.addHandshakeCompletedListener(listener);
            socket.removeHandshakeCompletedListener(listener);
            try { socket.removeHandshakeCompletedListener(listener); }
            catch (IllegalArgumentException expected) { System.out.println("removed"); }
            try { socket.addHandshakeCompletedListener(null); }
            catch (IllegalArgumentException expected) { System.out.println("null listener"); }
            SSLSession session = ctx.createSSLEngine().getSession();
            HandshakeCompletedEvent event = new HandshakeCompletedEvent(socket, session);
            System.out.println((event.getSource() == socket) + ":" + (event.getSocket() == socket)
                    + ":" + (event.getSession() == session));
            System.out.println(event.getCipherSuite().equals(session.getCipherSuite()));
            System.out.println(event.getLocalCertificates() == null && event.getLocalPrincipal() == null);
            try { event.getPeerCertificates(); }
            catch (SSLPeerUnverifiedException expected) { System.out.println("unverified"); }
            HostnameVerifier verifier = (host, current) -> current == session && "localhost".equals(host);
            System.out.println(verifier.verify("localhost", event.getSession()));
        }
    }
}
