// Compile the provider tests together so reflective service discovery is linked once.
public class SecurityProvidersProbe {
    public static void main(String[] args) throws Exception {
        OpenSslAgreementProbe.main(args);
        JcaDigestSignatureProbe.main(args);
        JceServicesProbe.main(args);
    }
}
