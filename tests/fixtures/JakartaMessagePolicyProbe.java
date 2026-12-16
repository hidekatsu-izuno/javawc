import jakarta.security.auth.message.MessageInfo;
import jakarta.security.auth.message.MessagePolicy;
import jakarta.security.auth.message.MessagePolicy.*;
import jakarta.security.auth.message.callback.*;
import java.math.BigInteger;
import java.security.KeyStore;
import java.security.cert.Certificate;
import javax.crypto.spec.SecretKeySpec;
import javax.security.auth.x500.X500Principal;

public class JakartaMessagePolicyProbe {
    static class Sender implements ProtectionPolicy {
        public String getID() { return AUTHENTICATE_SENDER; }
    }

    static class Header implements Target {
        private Object value;
        public Object get(MessageInfo message) { return value; }
        public void put(MessageInfo message, Object data) { value = data; }
        public void remove(MessageInfo message) { value = null; }
    }

    static void policies() throws Exception {
        Sender sender = new Sender();
        Header header = new Header();
        Header[] targets = {header};
        TargetPolicy target = new TargetPolicy(targets, sender);
        targets[0] = null;
        Target[] stored = target.getTargets();
        System.out.println(stored instanceof Header[] && stored[0] == header);
        stored[0].put(null, "message");
        System.out.println(stored[0].get(null));
        stored[0].remove(null);
        System.out.println(stored[0].get(null) == null);
        stored[0] = null;
        System.out.println(target.getTargets()[0] == null);
        System.out.println(target.getProtectionPolicy().getID());
        System.out.println(ProtectionPolicy.class.getField("AUTHENTICATE_CONTENT").get(null));
        System.out.println(new TargetPolicy(null, sender).getTargets() == null);
        System.out.println(new TargetPolicy(new Target[0], sender).getTargets() == null);
        TargetPolicy[] policies = {target};
        MessagePolicy policy = new MessagePolicy(policies, true);
        policies[0] = null;
        TargetPolicy[] copy = policy.getTargetPolicies();
        System.out.println(policy.isMandatory() && copy[0] == target);
        copy[0] = null;
        System.out.println(policy.getTargetPolicies()[0] == target);
        System.out.println(new MessagePolicy(new TargetPolicy[0], false).getTargetPolicies().length);
        try {
            new MessagePolicy(null, false);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        try {
            new TargetPolicy(null, null);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }

    static void callbacks() throws Exception {
        byte[] bytes = {1, 2};
        var id = new PrivateKeyCallback.SubjectKeyIDRequest(bytes);
        var digest = new PrivateKeyCallback.DigestRequest(bytes, "SHA-256");
        bytes[0] = 3;
        System.out.println(id.getSubjectKeyID()[0]);
        System.out.println(id.getSubjectKeyID() == id.getSubjectKeyID());
        System.out.println(new PrivateKeyCallback.SubjectKeyIDRequest(null).getSubjectKeyID() == null);
        System.out.println(digest.getAlgorithm());
        System.out.println(digest.getDigest() == bytes);
        var issuer = new X500Principal("CN=example");
        var serial = new PrivateKeyCallback.IssuerSerialNumRequest(issuer, BigInteger.ONE);
        System.out.println(serial.getIssuer() == issuer && serial.getSerialNum() == BigInteger.ONE);
        var request = new PrivateKeyCallback.AliasRequest("server");
        var callback = new PrivateKeyCallback(request);
        System.out.println(((PrivateKeyCallback.AliasRequest) callback.getRequest()).getAlias());
        Certificate[] chain = new Certificate[0];
        callback.setKey(null, chain);
        System.out.println(callback.getChain() == chain && callback.getKey() == null);
        var secret = new SecretKeyCallback(new SecretKeyCallback.AliasRequest("shared"));
        System.out.println(((SecretKeyCallback.AliasRequest) secret.getRequest()).getAlias());
        var key = new SecretKeySpec(new byte[16], "AES");
        secret.setKey(key);
        System.out.println(secret.getKey() == key);
        var trust = new TrustStoreCallback();
        KeyStore store = KeyStore.getInstance("PKCS12");
        trust.setTrustStore(store);
        System.out.println(trust.getTrustStore() == store);
        var cert = new CertStoreCallback();
        cert.setCertStore(null);
        System.out.println(cert.getCertStore() == null);
    }

    public static void main(String[] args) throws Exception {
        policies();
        callbacks();
    }
}
