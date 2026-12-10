import java.security.KeyStore;
import java.security.cert.*;
import java.util.Collections;
public class PkixBuilderParametersProbe {
    public static void main(String[] args) throws Exception {
        X509Certificate cert = (X509Certificate) CertificateFactory.getInstance("X.509")
                .generateCertificate(PkixBuilderParametersProbe.class.getResourceAsStream("/actual.cer"));
        X509CertSelector selector = new X509CertSelector();
        selector.setCertificate(cert);
        selector.setBasicConstraints(0);
        PKIXBuilderParameters params = new PKIXBuilderParameters(
                Collections.singleton(new TrustAnchor(cert, null)), selector);
        System.out.println("init=" + params.getMaxPathLength() + ":" + params.getTrustAnchors().size()
                + ":" + params.isRevocationEnabled());
        selector.setBasicConstraints(2);
        X509CertSelector target = (X509CertSelector) params.getTargetCertConstraints();
        System.out.println("target=" + (target != selector) + ":" + target.getBasicConstraints()
                + ":" + (target.getCertificate() == cert));
        params.setMaxPathLength(0);
        try { params.setMaxPathLength(-2); }
        catch (IllegalArgumentException e) { System.out.println("invalid=" + e.getMessage()); }
        System.out.println("after=" + params.getMaxPathLength());
        params.setMaxPathLength(-1);
        PKIXBuilderParameters copy = (PKIXBuilderParameters) params.clone();
        copy.setMaxPathLength(3);
        System.out.println("clone=" + copy.getClass().getName() + ":" + params.getMaxPathLength()
                + ":" + copy.getMaxPathLength());
        KeyStore store = KeyStore.getInstance("PKCS12");
        store.load(null, null);
        store.setCertificateEntry("anchor", cert);
        PKIXBuilderParameters fromStore = new PKIXBuilderParameters(store, null);
        System.out.println("store=" + fromStore.getMaxPathLength() + ":" + fromStore.getTrustAnchors().size()
                + ":" + (fromStore.getTargetCertConstraints() == null));
    }
}
