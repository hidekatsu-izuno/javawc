import java.security.KeyStore;
import java.security.Security;
import java.security.cert.CertPathBuilder;
import java.security.cert.CertPathValidator;
import java.security.cert.CertStore;
import javax.net.ssl.KeyManagerFactory;
import javax.net.ssl.TrustManagerFactory;

public class SecurityPropertiesProbe {
    static void show() {
        System.out.println(Security.getProperty("keystore.type") + "|" + KeyStore.getDefaultType()
            + "|" + Security.getProperty("keystore.type.compat")
            + "|" + Security.getProperty("ssl.KeyManagerFactory.algorithm") + "|" + KeyManagerFactory.getDefaultAlgorithm()
            + "|" + Security.getProperty("ssl.TrustManagerFactory.algorithm") + "|" + TrustManagerFactory.getDefaultAlgorithm()
            + "|" + Security.getProperty("jdk.sasl.disabledMechanisms") + "|" + Security.getProperty("security.overridePropertiesFile"));
        System.out.println(Security.getProperty("certstore.type") + "|" + CertStore.getDefaultType()
            + "|" + Security.getProperty("certpathbuilder.type") + "|" + CertPathBuilder.getDefaultType()
            + "|" + Security.getProperty("certpathvalidator.type") + "|" + CertPathValidator.getDefaultType()
            + "|" + Security.getProperty("jdk.epkcs8.defaultAlgorithm"));
    }

    public static void main(String[] args) {
        try {
            show();
            System.setProperty("java.security.properties", "=missing");
            Security.setProperty("keystore.type", "  changed  ");
            Security.setProperty("certstore.type", " Collection ");
            Security.setProperty("certpathbuilder.type", " ChangedBuilder ");
            Security.setProperty("certpathvalidator.type", " ChangedValidator ");
            show();
        } catch (Throwable failure) {
            System.out.println(failure.getClass().getName());
            if (failure.getCause() != null) System.out.println(failure.getCause().getClass().getName());
        }
    }
}
