import java.io.ByteArrayInputStream;
import java.security.*;
import java.util.*;
import javax.xml.crypto.*;
import javax.xml.crypto.dsig.*;
import javax.xml.crypto.dsig.dom.DOMSignContext;
import javax.xml.crypto.dsig.spec.*;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public class XmlDsigFactoryProbe {
    public static void main(String[] args) throws Exception {
        XMLSignatureFactory f = XMLSignatureFactory.getInstance("DOM", "XMLDSig");
        Provider p = f.getProvider();
        System.out.println(p.getName());
        System.out.println(XMLSignatureFactory.getInstance("DOM", p).getProvider() == p);
        System.out.println(f.getKeyInfoFactory().getProvider() == p);
        System.out.println(f.getURIDereferencer() != null);
        try { XMLSignatureFactory.getInstance("DOM", "missing"); }
        catch (NoSuchProviderException e) { System.out.println("missing"); }
        try { XMLSignatureFactory.getInstance("missing", p); }
        catch (NoSuchMechanismException e) { System.out.println("mechanism"); }

        DigestMethod digest = f.newDigestMethod(DigestMethod.SHA256, null);
        Transform env = f.newTransform(Transform.ENVELOPED, (TransformParameterSpec)null);
        CanonicalizationMethod canon = f.newCanonicalizationMethod(
            CanonicalizationMethod.INCLUSIVE, (C14NMethodParameterSpec)null);
        SignatureMethod method = f.newSignatureMethod(
            "http://www.w3.org/2001/04/xmldsig-more#rsa-sha256", null);
        byte[] bytes = {65, 66, 67};
        ByteArrayInputStream in = new ByteArrayInputStream(bytes);
        Data result = new OctetStreamData(in);
        List<Transform> applied = Collections.singletonList(canon);
        try { f.newReference("", digest, Collections.emptyList(), result, null, null, null); }
        catch (NullPointerException e) { System.out.println("empty"); }
        try { f.newReference("", digest, applied, null, null, null, null); }
        catch (NullPointerException e) { System.out.println("null"); }

        Reference both = f.newReference("", digest, Collections.singletonList(env),
            result, applied, "kind", "both");
        System.out.println(both.getTransforms().size());
        System.out.println(both.getTransforms().get(0).getAlgorithm());
        System.out.println(both.getTransforms().get(1).getAlgorithm());
        System.out.println(both.getId());
        System.out.println(both.getType());
        Reference ref = f.newReference("urn:test", digest, applied, result, null, null, null);
        Reference dom = f.newReference("", digest, Collections.singletonList(env), null, null);
        System.out.println(ref.getDereferencedData() == null);
        SignedInfo info = f.newSignedInfo(canon, method, Arrays.asList(ref, dom));
        XMLSignature signature = f.newXMLSignature(info, null);
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElementNS(null, "root");
        doc.appendChild(root);
        KeyPairGenerator gen = KeyPairGenerator.getInstance("RSA");
        gen.initialize(2048);
        KeyPair pair = gen.generateKeyPair();
        DOMSignContext context = new DOMSignContext(pair.getPrivate(), root);
        context.setProperty("javax.xml.crypto.dsig.cacheReference", Boolean.TRUE);
        System.out.println(in.available());
        signature.sign(context);
        System.out.println(Arrays.equals(MessageDigest.getInstance("SHA-256").digest(bytes), ref.getDigestValue()));
        System.out.println(ref.getDereferencedData() instanceof OctetStreamData);
        NodeSetData nodes = (NodeSetData)dom.getDereferencedData();
        boolean found = false;
        for (Object node : nodes) {
            if ("root".equals(((Node)node).getNodeName())) found = true;
        }
        System.out.println(found);
    }
}
