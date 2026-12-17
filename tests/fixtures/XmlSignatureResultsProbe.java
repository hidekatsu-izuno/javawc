import java.io.*;
import java.security.*;
import java.util.Collections;
import javax.xml.crypto.*;
import javax.xml.crypto.dsig.*;
import javax.xml.crypto.dsig.dom.*;
import javax.xml.crypto.dsig.spec.*;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class XmlSignatureResultsProbe {
    public static void main(String[] args) throws Exception {
        Exception cause = new Exception("inner");
        NoSuchMechanismException unavailable = new NoSuchMechanismException("mechanism", cause);
        System.out.println(unavailable.getCause() == cause);
        System.out.println(new NoSuchMechanismException(cause).getCause() == cause);
        System.out.println(new KeySelectorException(cause).getCause() == cause);
        System.out.println(new MarshalException(cause).getCause() == cause);
        System.out.println(new URIReferenceException(cause).getCause() == cause);
        System.out.println(new XMLSignatureException(cause).getCause() == cause);
        System.out.println(new TransformException(cause).getCause() == cause);
        StringWriter trace = new StringWriter();
        unavailable.printStackTrace(new PrintWriter(trace));
        System.out.println(trace.toString().contains("mechanism"));
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        new XMLSignatureException("signature", cause).printStackTrace(new PrintStream(bytes));
        System.out.println(bytes.toString().contains("signature"));

        XMLSignatureFactory f = XMLSignatureFactory.getInstance("DOM");
        DigestMethod digest = f.newDigestMethod(DigestMethod.SHA256, null);
        Transform env = f.newTransform(Transform.ENVELOPED, (TransformParameterSpec)null);
        Reference ref = f.newReference("", digest, Collections.singletonList(env), null, null);
        CanonicalizationMethod canonical = f.newCanonicalizationMethod(
            CanonicalizationMethod.INCLUSIVE, (C14NMethodParameterSpec)null);
        SignatureMethod method = f.newSignatureMethod(
            "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256", null);
        System.out.println(digest.getParameterSpec() == null && method.getParameterSpec() == null
            && canonical.getParameterSpec() == null);
        SignedInfo info = f.newSignedInfo(canonical, method, Collections.singletonList(ref));
        XMLSignature signature = f.newXMLSignature(info, null);
        System.out.println(info.getCanonicalizedData() == null && ref.getDigestInputStream() == null
            && signature.getKeySelectorResult() == null);
        DocumentBuilderFactory factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        Document doc = factory.newDocumentBuilder().newDocument();
        Element root = doc.createElementNS(null, "root");
        doc.appendChild(root);
        KeyPairGenerator gen = KeyPairGenerator.getInstance("RSA");
        gen.initialize(2048);
        KeyPair pair = gen.generateKeyPair();
        DOMSignContext context = new DOMSignContext(pair.getPrivate(), root);
        context.setProperty("javax.xml.crypto.dsig.cacheReference", Boolean.TRUE);
        signature.sign(context);
        System.out.println(signature.getKeySelectorResult().getKey() == pair.getPrivate());
        System.out.println(info.getCanonicalizedData().read() == '<');
        InputStream input = ref.getDigestInputStream();
        MessageDigest check = MessageDigest.getInstance("SHA-256");
        int b;
        while ((b = input.read()) >= 0) check.update((byte)b);
        System.out.println(java.util.Arrays.equals(check.digest(), ref.getDigestValue()));
    }
}
