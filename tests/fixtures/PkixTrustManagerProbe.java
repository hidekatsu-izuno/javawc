import java.io.InputStream;
import java.security.KeyStore;
import java.security.cert.CertPathParameters;
import java.security.cert.CertStore;
import java.security.cert.CertificateException;
import java.security.cert.CertificateFactory;
import java.security.cert.CollectionCertStoreParameters;
import java.security.cert.PKIXBuilderParameters;
import java.security.cert.PKIXParameters;
import java.security.cert.TrustAnchor;
import java.security.cert.X509CertSelector;
import java.security.cert.X509Certificate;
import java.util.Collections;
import java.util.Date;
import javax.net.ssl.CertPathTrustManagerParameters;
import javax.net.ssl.ManagerFactoryParameters;
import javax.net.ssl.SSLContext;
import javax.net.ssl.SSLEngine;
import javax.net.ssl.TrustManager;
import javax.net.ssl.TrustManagerFactory;
import javax.net.ssl.X509ExtendedTrustManager;

public final class PkixTrustManagerProbe {
    private static final class MutableParameters implements CertPathParameters {
        int value;

        MutableParameters(int value) {
            this.value = value;
        }

        @Override
        public Object clone() {
            return new MutableParameters(value);
        }
    }

    private interface Checked {
        void run() throws Exception;
    }

    private static void check(String label, boolean detail, Checked action) {
        try {
            action.run();
            System.out.println(label + "|ok");
        } catch (Exception failure) {
            String failureType = failure instanceof CertificateException
                    ? CertificateException.class.getSimpleName()
                    : failure.getClass().getSimpleName();
            System.out.println(label + "|" + failureType
                    + (detail ? "|" + failure.getMessage() : ""));
        }
    }

    private static X509Certificate certificate(String name) throws Exception {
        try (InputStream input = PkixTrustManagerProbe.class.getResourceAsStream("/certs/" + name + ".der")) {
            return (X509Certificate) CertificateFactory.getInstance("X.509").generateCertificate(input);
        }
    }

    private static X509ExtendedTrustManager manager(PKIXBuilderParameters parameters) throws Exception {
        TrustManagerFactory factory = TrustManagerFactory.getInstance("SunPKIX");
        factory.init(new CertPathTrustManagerParameters(parameters));
        return (X509ExtendedTrustManager) factory.getTrustManagers()[0];
    }

    public static void main(String[] args) throws Exception {
        MutableParameters source = new MutableParameters(7);
        CertPathTrustManagerParameters snapshot = new CertPathTrustManagerParameters(source);
        source.value = 8;
        MutableParameters first = (MutableParameters) snapshot.getParameters();
        first.value = 9;
        System.out.println("clone|" + (first != source) + "|"
                + ((MutableParameters) snapshot.getParameters()).value);
        check("null-parameters", true, () -> new CertPathTrustManagerParameters(null));
        check("wrong-clone", false, () -> new CertPathTrustManagerParameters(() -> "bad"));
        CertPathTrustManagerParameters nullClone = new CertPathTrustManagerParameters(() -> null);
        check("null-clone", true, nullClone::getParameters);

        X509Certificate root = certificate("Root");
        X509Certificate intermediate = certificate("Inter");
        X509Certificate leaf = certificate("Leaf");
        KeyStore store = KeyStore.getInstance("PKCS12");
        store.load(null, null);
        store.setCertificateEntry("root", root);
        PKIXBuilderParameters params = new PKIXBuilderParameters(store, new X509CertSelector());
        params.setDate(new Date(leaf.getNotBefore().getTime() + 60000));
        params.setRevocationEnabled(false);
        params.setMaxPathLength(1);
        params.addCertStore(CertStore.getInstance("Collection",
                new CollectionCertStoreParameters(Collections.singletonList(intermediate))));

        TrustManagerFactory factory = TrustManagerFactory.getInstance("X.509");
        check("factory-null", true, () -> factory.init((ManagerFactoryParameters) null));
        check("factory-type", true, () -> factory.init(snapshot));
        check("factory-base-params", true, () -> factory.init(new CertPathTrustManagerParameters(
                new PKIXParameters(Collections.singleton(new TrustAnchor(root, null))))));
        check("factory-simple", true, () -> TrustManagerFactory.getInstance("SunX509")
                .init(new CertPathTrustManagerParameters(params)));
        factory.init(new CertPathTrustManagerParameters(params));
        TrustManager[] managers = factory.getTrustManagers();
        X509ExtendedTrustManager trust = (X509ExtendedTrustManager) managers[0];
        managers[0] = null;
        X509Certificate[] issuers = trust.getAcceptedIssuers();
        issuers[0] = null;
        System.out.println("factory|" + factory.getAlgorithm() + "|"
                + (factory.getTrustManagers()[0] == trust) + "|" + root.equals(trust.getAcceptedIssuers()[0]));
        X509Certificate[] peer = { leaf };
        check("chain-null", true, () -> trust.checkServerTrusted(null, "RSA"));
        check("auth-empty", true, () -> trust.checkServerTrusted(peer, ""));
        check("server", false, () -> trust.checkServerTrusted(peer, "ECDHE_RSA"));
        check("client", false, () -> trust.checkClientTrusted(peer, "RSA"));
        check("server-key-usage", false, () -> trust.checkServerTrusted(peer, "RSA"));
        check("trusted-anchor", false, () -> trust.checkServerTrusted(new X509Certificate[] { root }, "RSA"));
        SSLContext context = SSLContext.getInstance("TLS");
        context.init(null, new TrustManager[] { trust }, null);
        SSLEngine engine = context.createSSLEngine();
        System.out.println("context|" + (engine != null));
        check("engine-null", false, () -> trust.checkServerTrusted(peer, "ECDHE_RSA", (SSLEngine) null));

        params.setMaxPathLength(0);
        X509ExtendedTrustManager depth = manager(params);
        check("path-depth", false, () -> depth.checkServerTrusted(peer, "ECDHE_RSA"));
        check("complete-chain", false, () -> depth.checkServerTrusted(
                new X509Certificate[] { leaf, intermediate }, "ECDHE_RSA"));
        params.setMaxPathLength(1);
        params.setDate(new Date(0));
        X509ExtendedTrustManager expired = manager(params);
        check("path-date", false, () -> expired.checkServerTrusted(peer, "ECDHE_RSA"));
        check("unchanged", false, () -> trust.checkServerTrusted(peer, "ECDHE_RSA"));
    }
}
