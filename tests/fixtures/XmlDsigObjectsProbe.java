import java.util.*;
import javax.xml.crypto.XMLStructure;
import javax.xml.crypto.dsig.*;

public class XmlDsigObjectsProbe {
    @SuppressWarnings({"unchecked","rawtypes"})
    public static void main(String[] args) throws Exception {
        XMLSignatureFactory f = XMLSignatureFactory.getInstance("DOM");
        Reference ref = f.newReference("#root", f.newDigestMethod(DigestMethod.SHA256, null));
        List<Reference> refs = new ArrayList<>();
        refs.add(ref);
        Manifest m = f.newManifest(refs, "manifest");
        refs.clear();
        System.out.println(m.getId());
        System.out.println(m.getReferences().get(0) == ref);
        try { m.getReferences().clear(); } catch (UnsupportedOperationException e) { System.out.println("read-only"); }
        SignatureProperty prop = f.newSignatureProperty(Collections.singletonList(m), "#signature", "p");
        SignatureProperties props = f.newSignatureProperties(Collections.singletonList(prop), "props");
        System.out.println(props.getProperties().get(0).getTarget());
        System.out.println(prop.getId());
        System.out.println(prop.getContent().get(0) == m);
        XMLObject object = f.newXMLObject(Collections.singletonList(props), "data", "text/xml", "urn:custom");
        System.out.println(object.getContent().get(0) == props);
        System.out.println(object.getId());
        System.out.println(object.getMimeType());
        System.out.println(object.getEncoding());
        System.out.println(f.newXMLObject(null, null, null, null).getContent().size());
        try { f.newManifest(refs); } catch (IllegalArgumentException e) { System.out.println("empty"); }
        try { f.newXMLObject((List)Collections.singletonList("bad"),null,null,null); }
        catch (ClassCastException e) { System.out.println("wrong type"); }
    }
}
