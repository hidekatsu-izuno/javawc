import java.security.cert.*;
import java.util.*;
public class PkixBuilderProbe {
    static X509Certificate cert(String stem) throws Exception {
        return (X509Certificate) CertificateFactory.getInstance("X.509")
                .generateCertificate(PkixBuilderProbe.class.getResourceAsStream("/certs/" + stem + ".der"));
    }
    static void build(String label, CertPathBuilder engine, X509Certificate target, TrustAnchor anchor,
            List<X509Certificate> certificates, int max) throws Exception {
        X509CertSelector selector = new X509CertSelector();
        selector.setCertificate(target);
        PKIXBuilderParameters params = new PKIXBuilderParameters(Collections.singleton(anchor), selector);
        params.setRevocationEnabled(false);
        params.setMaxPathLength(max);
        params.addCertStore(CertStore.getInstance("Collection", new CollectionCertStoreParameters(certificates)));
        try {
            PKIXCertPathBuilderResult result = (PKIXCertPathBuilderResult) engine.build(params);
            List<?> chain = result.getCertPath().getCertificates();
            System.out.println(label + "=" + chain.size() + ":" + (anchor == result.getTrustAnchor())
                    + ":" + (chain.isEmpty() || target.equals(chain.get(0)))
                    + ":" + target.getPublicKey().equals(result.getPublicKey()));
        } catch (CertPathBuilderException e) {
            System.out.println(label + "=" + e.getClass().getName() + ":" + e.getMessage());
        }
    }
    public static void main(String[] args) throws Exception {
        X509Certificate root = cert("Root"), leaf = cert("Leaf"), inter = cert("Inter"), direct = cert("Direct");
        TrustAnchor trust = new TrustAnchor(root, null);
        CertPathBuilder engine = CertPathBuilder.getInstance("pKiX", "SUN");
        System.out.println("factory=" + engine.getAlgorithm() + ":" + engine.getProvider().getName()
                + ":" + CertPathBuilder.getDefaultType());
        build("chain", engine, leaf, trust, Arrays.asList(leaf, inter), 1);
        build("narrow", engine, leaf, trust, Arrays.asList(leaf, inter), 0);
        build("missing", engine, leaf, trust, Collections.singletonList(leaf), -1);
        build("pinned", engine, direct, trust, Collections.<X509Certificate>emptyList(), 0);
        build("anchor", engine, root, trust, Collections.<X509Certificate>emptyList(), 0);
        try { engine.build(new PKIXParameters(Collections.singleton(trust))); }
        catch (Exception e) { System.out.println("params=" + e.getClass().getName() + ":" + e.getMessage()); }
    }
}
