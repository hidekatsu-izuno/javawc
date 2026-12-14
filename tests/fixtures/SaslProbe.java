import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.*;
import javax.security.auth.callback.*;
import javax.security.sasl.*;

public class SaslProbe {
    private static CallbackHandler handler(boolean authorize, boolean different) {
        return callbacks -> {
            for (Callback cb : callbacks) {
                if (cb instanceof NameCallback) {
                    ((NameCallback) cb).setName("fixture");
                } else if (cb instanceof PasswordCallback) {
                    ((PasswordCallback) cb).setPassword((different ? "other" : "example").toCharArray());
                } else if (cb instanceof AuthorizeCallback) {
                    AuthorizeCallback auth = (AuthorizeCallback) cb;
                    auth.setAuthorized(authorize && "fixture".equals(auth.getAuthenticationID()));
                    auth.setAuthorizedID("mapped");
                } else {
                    throw new UnsupportedCallbackException(cb);
                }
            }
        };
    }
    private static SaslClient client(String mechanism, CallbackHandler cb) throws Exception {
        return Sasl.createSaslClient(new String[]{"unsupported", mechanism}, "delegate", "demo", "local", null, cb);
    }
    private static void exchange(boolean authorize, boolean different) throws Exception {
        SaslClient c = client("CRAM-MD5", handler(true, false));
        SaslServer s = Sasl.createSaslServer("CRAM-MD5", "demo", "local", null, handler(authorize, different));
        System.out.println(c.getMechanismName() + " " + s.getMechanismName() + " " + c.hasInitialResponse());
        byte[] challenge = s.evaluateResponse(new byte[0]);
        byte[] answer = c.evaluateChallenge(challenge);
        Arrays.fill(challenge, (byte) 0);
        try {
            System.out.println(s.evaluateResponse(answer) == null);
            System.out.println(s.getAuthorizationID() + " " + s.getNegotiatedProperty(Sasl.QOP));
        } catch (SaslException expected) {
            System.out.println("rejected");
        }
        System.out.println(c.isComplete() + " " + s.isComplete() + " " + c.getNegotiatedProperty(Sasl.QOP));
        c.dispose();
        s.dispose();
    }
    public static void main(String[] args) throws Exception {
        SaslClient ext = client("EXTERNAL", null);
        System.out.println(ext.getMechanismName() + " " + ext.hasInitialResponse() + " " + ext.isComplete());
        System.out.println(new String(ext.evaluateChallenge(new byte[0]), StandardCharsets.UTF_8));
        System.out.println(ext.isComplete() + " " + ext.getNegotiatedProperty(Sasl.QOP));
        try { ext.evaluateChallenge(null); } catch (IllegalStateException expected) { System.out.println("already complete"); }
        SaslClient plain = client("PLAIN", handler(true, false));
        System.out.println(plain.getMechanismName() + " " + plain.hasInitialResponse() + " " + plain.isComplete());
        System.out.println(Arrays.equals(plain.evaluateChallenge(null), "delegate\0fixture\0example".getBytes(StandardCharsets.UTF_8)));
        System.out.println(plain.isComplete() + " " + plain.getNegotiatedProperty(Sasl.QOP));
        try { plain.wrap(new byte[0], 0, 0); } catch (SaslException expected) { System.out.println("no wrapping"); }
        Map<String,String> secure = Collections.singletonMap(Sasl.POLICY_NOPLAINTEXT, "TrUe");
        System.out.println(Sasl.createSaslClient(new String[]{"PLAIN"}, null, "demo", "local", secure, null) == null);
        System.out.println(Sasl.createSaslServer("unknown", "demo", "local", secure, null) == null);
        try { client("PLAIN", null); } catch (SaslException expected) { System.out.println("handler required"); }
        try { client("PLAIN", cb -> {throw new IOException();}); } catch (SaslException e) { System.out.println(e.getCause() instanceof IOException); }
        Enumeration<SaslClientFactory> factories = Sasl.getSaslClientFactories();
        while (factories.hasMoreElements()) {
            SaslClientFactory f = factories.nextElement();
            if (Arrays.asList(f.getMechanismNames(null)).contains("PLAIN")) {
                System.out.println(Arrays.toString(f.getMechanismNames(secure)));
                break;
            }
        }
        // Fixed synthetic challenge, independent of the server implementation.
        SaslClient cram = client("CRAM-MD5", handler(true, false));
        byte[] fixed = cram.evaluateChallenge("<fixed@local>".getBytes(StandardCharsets.US_ASCII));
        System.out.println(Arrays.equals(fixed, "fixture 90358164102284ed57249aa9870cde83".getBytes(StandardCharsets.US_ASCII)));
        try { cram.evaluateChallenge(fixed); } catch (IllegalStateException finished) { System.out.println("no reuse"); }
        SaslServer invalid = Sasl.createSaslServer("CRAM-MD5", "demo", "local", null, handler(true, false));
        try { invalid.evaluateResponse(new byte[]{1}); } catch (SaslException expected) { System.out.println("unexpected initial response"); }
        try { invalid.evaluateResponse(new byte[0]); } catch (IllegalStateException aborted) { System.out.println("aborted"); }
        exchange(true, false);
        exchange(false, false);
        exchange(true, true);
    }
}
