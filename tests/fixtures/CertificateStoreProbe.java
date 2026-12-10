import java.security.InvalidAlgorithmParameterException;
import java.security.NoSuchAlgorithmException;
import java.security.Provider;
import java.security.PublicKey;
import java.security.Security;
import java.security.cert.CRL;
import java.security.cert.CRLSelector;
import java.security.cert.CertSelector;
import java.security.cert.CertStore;
import java.security.cert.CertStoreException;
import java.security.cert.CertStoreParameters;
import java.security.cert.CertStoreSpi;
import java.security.cert.CertPathValidator;
import java.security.cert.Certificate;
import java.security.cert.CollectionCertStoreParameters;
import java.security.cert.PKIXParameters;
import java.security.cert.TrustAnchor;
import java.util.ArrayList;
import java.util.Collection;
import java.util.Collections;
import java.util.ConcurrentModificationException;
import java.util.List;

public class CertificateStoreProbe {
    private static final class TestCertificate extends Certificate {
        private final int id;

        TestCertificate(int id) {
            super("test");
            this.id = id;
        }

        public byte[] getEncoded() { return new byte[] {(byte) id}; }
        public void verify(PublicKey key) { }
        public void verify(PublicKey key, String provider) { }
        public PublicKey getPublicKey() { return null; }
        public String toString() { return "certificate-" + id; }
        public int hashCode() { return id; }
        public boolean equals(Object other) {
            return other instanceof TestCertificate && ((TestCertificate) other).id == id;
        }
    }

    private static final class TestCRL extends CRL {
        TestCRL() { super("test"); }
        public boolean isRevoked(Certificate certificate) { return false; }
        public String toString() { return "test-crl"; }
    }

    private static final class UnexportableKey implements PublicKey {
        public String getAlgorithm() { return "RSA"; }
        public String getFormat() { return null; }
        public byte[] getEncoded() { return null; }
    }

    private static final class OnlySecond implements CertSelector {
        int attempts;
        private final int initialFailures;

        OnlySecond(int initialFailures) { this.initialFailures = initialFailures; }

        public boolean match(Certificate certificate) {
            if (++attempts <= initialFailures) {
                throw new ConcurrentModificationException();
            }
            return ((TestCertificate) certificate).id == 2;
        }
        public Object clone() { return new OnlySecond(initialFailures); }
    }

    private static final class RejectCRL implements CRLSelector {
        int attempts;
        public boolean match(CRL crl) { attempts++; return false; }
        public Object clone() { return new RejectCRL(); }
    }

    private static final class CustomSpi extends CertStoreSpi {
        CustomSpi(CertStoreParameters parameters) throws InvalidAlgorithmParameterException {
            super(parameters);
        }

        public Collection<Certificate> engineGetCertificates(CertSelector selector) throws CertStoreException {
            if (selector == null) {
                return Collections.<Certificate>singleton(new TestCertificate(3));
            }
            throw new CertStoreException("custom failure");
        }

        public Collection<CRL> engineGetCRLs(CRLSelector selector) {
            return Collections.emptyList();
        }
    }

    private static final class CustomProvider extends Provider {
        CustomProvider() {
            super("Probe", 1.0, "probe");
            putService(new Service(this, "CertStore", "ProbeStore", CustomSpi.class.getName(),
                    Collections.<String>emptyList(), Collections.<String, String>emptyMap()) {
                public Object newInstance(Object parameters) throws NoSuchAlgorithmException {
                    try {
                        if (parameters == null) {
                            throw new InvalidAlgorithmParameterException("custom parameters required");
                        }
                        return new CustomSpi((CertStoreParameters) parameters);
                    } catch (InvalidAlgorithmParameterException failure) {
                        throw new NoSuchAlgorithmException(failure);
                    }
                }
            });
        }
    }

    public static void main(String[] args) throws Exception {
        List<Object> contents = new ArrayList<Object>();
        contents.add(new TestCertificate(1));
        contents.add(new TestCertificate(1));
        contents.add(new TestCertificate(2));
        contents.add(new TestCRL());
        contents.add(null);
        contents.add("ignored");
        CollectionCertStoreParameters parameters = new CollectionCertStoreParameters(contents);
        CollectionCertStoreParameters clone = (CollectionCertStoreParameters) parameters.clone();
        System.out.println("parameters=" + (clone != parameters) + "/" + (clone.getCollection() == contents));
        CertStore store = CertStore.getInstance("cOlLeCtIoN", parameters);
        System.out.println("standard=" + store.getType() + "/" + store.getProvider().getName());
        System.out.println("named=" + (CertStore.getInstance("Collection", parameters, "SUN").getProvider()
                == store.getProvider()));
        System.out.println("supplied=" + (CertStore.getInstance("Collection", parameters,
                Security.getProvider("SUN")).getProvider() == store.getProvider()));
        CollectionCertStoreParameters copy = (CollectionCertStoreParameters) store.getCertStoreParameters();
        System.out.println("copy=" + (copy != parameters) + "/" + (copy.getCollection() == contents)
                + "/" + (copy != store.getCertStoreParameters()));
        Collection<? extends Certificate> all = store.getCertificates(null);
        System.out.println("all=" + all.size() + "/" + all.contains(new TestCertificate(1)));
        all.clear();
        System.out.println("query=" + all.size() + "/" + store.getCertificates(null).size()
                + "/" + store.getCRLs(null).size());
        OnlySecond selector = new OnlySecond(2);
        Collection<? extends Certificate> selected = store.getCertificates(selector);
        System.out.println("selected=" + selected.iterator().next() + "/" + selected.size()
                + "/" + selector.attempts);
        RejectCRL rejectCRL = new RejectCRL();
        System.out.println("crls=" + store.getCRLs(rejectCRL).size() + "/" + rejectCRL.attempts);
        contents.add(new TestCertificate(3));
        System.out.println("live=" + store.getCertificates(null).size());
        try {
            store.getCertificates(new OnlySecond(15));
        } catch (ConcurrentModificationException expected) {
            System.out.println("retry=" + expected.getMessage());
        }
        System.out.println("default=" + CertStore.getDefaultType() + "/"
                + CertStore.getInstance("Collection", new CollectionCertStoreParameters()).getCRLs(null).size());
        Security.setProperty("certstore.type", "  Collection  ");
        Security.setProperty("certpathvalidator.type", " TestPKIX ");
        System.out.println("settings=" + CertStore.getDefaultType() + "/" + CertPathValidator.getDefaultType());
        try {
            CertStore.getInstance("Collection", null);
        } catch (InvalidAlgorithmParameterException expected) {
            System.out.println("invalid=" + expected.getMessage());
        }
        try {
            CertStore.getInstance("Unimplemented", parameters);
        } catch (NoSuchAlgorithmException expected) {
            System.out.println("unavailable=" + expected.getMessage());
        }
        try {
            CertStore.getInstance("Unimplemented", parameters, "SUN");
        } catch (NoSuchAlgorithmException expected) {
            System.out.println("missing=" + expected.getMessage());
        }
        Provider custom = new CustomProvider();
        CertStore specialized = CertStore.getInstance("ProbeStore", parameters, custom);
        System.out.println("external=" + (specialized.getProvider() == custom) + "/"
                + specialized.getCertificates(null).iterator().next());
        try {
            specialized.getCertificates(new OnlySecond(0));
        } catch (CertStoreException expected) {
            System.out.println("external-query=" + expected.getMessage());
        }
        try {
            CertStore.getInstance("ProbeStore", null, custom);
        } catch (InvalidAlgorithmParameterException expected) {
            System.out.println("external-parameters=" + expected.getMessage());
        }
        Provider.Service service = store.getProvider().getService("CertStore", "Collection");
        System.out.println("service=" + service.getClassName());
        PKIXParameters pkix = new PKIXParameters(Collections.singleton(
                new TrustAnchor("CN=Example", new UnexportableKey(), null)));
        List<CertStore> input = new ArrayList<CertStore>();
        input.add(store);
        pkix.setCertStores(input);
        List<CertStore> snapshot = pkix.getCertStores();
        input.clear();
        pkix.addCertStore(null);
        PKIXParameters cloned = (PKIXParameters) pkix.clone();
        cloned.addCertStore(specialized);
        System.out.println("pkix=" + (snapshot.get(0) == store) + "/" + pkix.getCertStores().size()
                + "/" + cloned.getCertStores().size());
        try {
            snapshot.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("pkix-immutable=" + snapshot.size());
        }
        try {
            pkix.setCertStores(Collections.singletonList((CertStore) null));
        } catch (ClassCastException expected) {
            System.out.println("pkix-invalid=" + expected.getMessage() + "/" + pkix.getCertStores().size());
        }
        pkix.setCertStores(null);
        System.out.println("pkix-empty=" + pkix.getCertStores().size());
        pkix.setTargetCertConstraints(selector);
        System.out.println("target=" + (selector != pkix.getTargetCertConstraints()) + "/"
                + (pkix.getTargetCertConstraints() != pkix.getTargetCertConstraints()));
        pkix.setTargetCertConstraints(null);
        System.out.println("target-empty=" + (pkix.getTargetCertConstraints() == null));
        System.out.println("types=" + new TestCertificate(1).getType() + "/" + new TestCRL().getType());
        System.out.println("store-generic=" + CertStore.class.getMethod("getCRLs", CRLSelector.class)
                .getGenericReturnType());
        System.out.println("store-throws=" + CertStore.class.getMethod("getCRLs", CRLSelector.class)
                .getExceptionTypes()[0].getName());
    }
}
