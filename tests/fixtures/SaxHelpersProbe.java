import java.util.Arrays;
import java.util.Collections;
import org.xml.sax.helpers.*;

@SuppressWarnings("deprecation")
public class SaxHelpersProbe {
    public static void main(String[] args) {
        LocatorImpl a = new LocatorImpl();
        a.setPublicId("public");
        a.setSystemId("system");
        a.setColumnNumber(3);
        a.setLineNumber(12);
        LocatorImpl b = new LocatorImpl(a);
        a.setLineNumber(13);
        System.out.println(b.getPublicId()+":"+b.getSystemId()+":"+b.getLineNumber()+":"+b.getColumnNumber());

        AttributeListImpl list = new AttributeListImpl();
        list.addAttribute("a","ID","1");
        list.addAttribute("a","CDATA","2");
        AttributeListImpl copy = new AttributeListImpl(list);
        list.removeAttribute("a");
        System.out.println(list.getValue(0)+":"+copy.getType("a")+":"+copy.getValue("missing"));
        AttributesImpl attrs = new AttributesImpl();
        for(int i=0;i<13;i++) attrs.addAttribute("u","a"+i,"p:a"+i,"CDATA","v"+i);
        attrs.removeAttribute(1);
        attrs.setAttribute(0,"v","n","q:n","ID","z");
        AttributesImpl saved = new AttributesImpl(attrs);
        attrs.clear();
        saved.setURI(0,"ns");
        saved.setLocalName(0,"name");
        saved.setQName(0,"p:name");
        saved.setType(0,"IDREF");
        saved.setValue(0,"ref");
        System.out.println(saved.getLength()+":"+saved.getIndex("ns","name")+":"+saved.getType("p:name")
                +":"+saved.getValue("ns","name")+":"+saved.getValue(1)+":"+saved.getQName(11)+":"+saved.getLocalName(12));
        try { saved.removeAttribute(-1); } catch (ArrayIndexOutOfBoundsException ex) { System.out.println(ex.getMessage()); }
        NamespaceSupport ns = new NamespaceSupport();
        ns.setNamespaceDeclUris(true);
        ns.declarePrefix("","default");
        ns.declarePrefix("p","first");
        ns.pushContext();
        ns.declarePrefix("p","second");
        System.out.println(ns.declarePrefix("xml","bad")+":"+ns.getURI("p")+":"+ns.getPrefix("second"));
        System.out.println(Collections.list(ns.getDeclaredPrefixes()));
        System.out.println(Collections.list(ns.getPrefixes("second")));
        String[] parts=new String[3];
        for (String name : new String[]{"p:a","xmlns:p","a","x:b"}) {
            System.out.println(Arrays.toString(ns.processName(name,parts,false)));
            System.out.println(Arrays.toString(ns.processName(name,parts,true)));
        }
        try { ns.setNamespaceDeclUris(false); } catch (IllegalStateException ex) {System.out.println("nested");}
        ns.popContext();
        System.out.println(ns.getURI("p"));
        ns.reset();
        System.out.println(ns.getURI("p")+":"+ns.isNamespaceDeclUris()+":"+Collections.list(ns.getPrefixes()));
    }
}
