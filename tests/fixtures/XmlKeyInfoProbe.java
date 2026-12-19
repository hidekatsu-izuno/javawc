import java.util.*;
import javax.xml.crypto.*;
import javax.xml.crypto.dom.*;
import javax.xml.crypto.dsig.keyinfo.*;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;

public final class XmlKeyInfoProbe {
    static final class Context extends DOMCryptoContext {}
    public static void main(String[] args) throws Exception {
        KeyInfoFactory f = KeyInfoFactory.getInstance();
        System.out.println(f.getProvider().getName());
        System.out.println(KeyInfoFactory.getInstance("DOM", f.getProvider()).getMechanismType());
        System.out.println(KeyInfoFactory.getInstance("DOM", "XMLDSig").getMechanismType());
        System.out.println(f.getURIDereferencer() != null);
        byte[] id = {1,2,3,4,5,6,7,8};
        byte[] packet = {(byte)0xc6,1,9};
        PGPData key = f.newPGPData(id, packet, null);
        id[0] = 0;
        key.getKeyPacket()[0] = 0;
        System.out.println(Arrays.toString(key.getKeyId()));
        System.out.println(Arrays.toString(key.getKeyPacket()));
        System.out.println(key.getExternalElements().isEmpty());
        System.out.println(f.newPGPData(packet, null).getKeyId() == null);
        System.out.println(f.newPGPData(id).getKeyPacket() == null);
        try { f.newPGPData(new byte[3]); }
        catch (IllegalArgumentException e) { System.out.println("short id"); }
        try { f.newPGPData(new byte[3], null); }
        catch (IllegalArgumentException e) { System.out.println("invalid packet"); }
        RetrievalMethod retrieval = f.newRetrievalMethod("#test", PGPData.TYPE, List.of());
        System.out.println(retrieval.getURI() + " " + retrieval.getType());
        System.out.println(retrieval.getTransforms().size());
        System.out.println(f.newRetrievalMethod("").getType() == null);
        Context context = new Context();
        context.setDefaultNamespacePrefix("ds");
        Document document = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = document.createElement("root");
        document.appendChild(root);
        KeyInfo info = f.newKeyInfo(List.of(key, retrieval, f.newKeyName("name")), "k");
        info.marshal(new DOMStructure(root), context);
        Node child = root.getFirstChild();
        System.out.println(child.getLocalName() + ":" + child.getPrefix());
        KeyInfo copy = f.unmarshalKeyInfo(new DOMStructure(child));
        System.out.println(copy.getId() + ":" + copy.getContent().size());
        System.out.println(Arrays.toString(((PGPData)copy.getContent().get(0)).getKeyId()));
        System.out.println(((RetrievalMethod)copy.getContent().get(1)).getURI());
        System.out.println(((KeyName)copy.getContent().get(2)).getName());
        Data data = new OctetStreamData(new java.io.ByteArrayInputStream(packet));
        context.setURIDereferencer((reference,ctx) -> {
            System.out.println(reference.getURI());
            return data;
        });
        System.out.println(retrieval.dereference(context) == data);
    }
}
