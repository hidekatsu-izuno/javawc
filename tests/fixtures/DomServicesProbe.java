import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.*;
import org.w3c.dom.bootstrap.DOMImplementationRegistry;
import org.w3c.dom.events.*;
import org.w3c.dom.ls.*;

public class DomServicesProbe implements DOMImplementationSource {
    private final DOMImplementation provider;
    DomServicesProbe(DOMImplementation p) { provider = p; }
    public DOMImplementation getDOMImplementation(String features) {
        return "custom".equals(features) ? provider : null;
    }
    public DOMImplementationList getDOMImplementationList(String features) {
        final DOMImplementation found = getDOMImplementation(features);
        return new DOMImplementationList() {
            public DOMImplementation item(int i) { return i == 0 ? found : null; }
            public int getLength() { return found == null ? 0 : 1; }
        };
    }
    private static void log(Event event) {
        Node current = (Node)event.getCurrentTarget();
        System.out.println(event.getType() + " " + event.getEventPhase() + " " + current.getNodeName()
            + " " + ((Node)event.getTarget()).getNodeName());
    }
    public static void main(String[] args) throws Exception {
        DOMImplementationRegistry registry = DOMImplementationRegistry.newInstance();
        for (String f : new String[]{"", "XML 3.0 LS 3.0", "+LS 3.0", "Events 2.0", "Traversal 2.0 Range 2.0", "Views 2.0", "xyz", "Core 6.0"}) {
            DOMImplementation found = registry.getDOMImplementation(f);
            DOMImplementationList list = registry.getDOMImplementationList(f);
            System.out.println(f + " " + list.getLength() + " " + (found == list.item(0)) + " " + (list.item(list.getLength()) == null));
        }
        DOMImplementation provider = registry.getDOMImplementation("LS");
        System.out.println(provider.hasFeature("XML", "3.0") + " " + (provider.getFeature("LS", "3.0") == provider));
        DomServicesProbe custom = new DomServicesProbe(provider);
        registry.addSource(custom);
        registry.addSource(custom);
        System.out.println((registry.getDOMImplementation("custom") == provider) + " " + registry.getDOMImplementationList("custom").getLength());

        DOMImplementationLS ls = (DOMImplementationLS)provider;
        Document created = provider.createDocument("urn:test", "t:r", null);
        System.out.println(created.getDocumentElement().getNamespaceURI() + created.getDocumentElement().getNodeName());
        LSParser parser = ls.createLSParser(DOMImplementationLS.MODE_SYNCHRONOUS, null);
        LSInput input = ls.createLSInput();
        input.setStringData("<root><child>text &amp; more</child></root>");
        Document parsed = parser.parse(input);
        System.out.println(parsed.getInputEncoding());
        System.out.println(parser.getAsync() + " " + parser.getBusy());
        System.out.println(ls.createLSSerializer().writeToString(parsed));
        LSSerializer serializer = ls.createLSSerializer();
        LSOutput output = ls.createLSOutput();
        java.io.StringWriter writer = new java.io.StringWriter();
        output.setCharacterStream(writer);
        System.out.println(serializer.write(parsed, output));
        System.out.println(writer.toString());
        serializer = ls.createLSSerializer();
        output.setCharacterStream(null);
        java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
        output.setByteStream(bytes);
        output.setEncoding("UTF-8");
        System.out.println(serializer.write(parsed, output));
        System.out.println(bytes.toString("UTF-8"));
        LSResourceResolver resolver = (type, ns, pub, system, base) -> input;
        System.out.println(resolver.resolveResource(null, null, null, null, null) == input);
        System.out.println(DOMImplementationRegistry.class.getField("PROPERTY").get(null));
        System.out.println(Event.class.getField("BUBBLING_PHASE").getShort(null));
        input.setCharacterStream(new java.io.StringReader("<reader/>"));
        System.out.println(parser.parse(input).getDocumentElement().getNodeName());
        input.setCharacterStream(null);
        input.setByteStream(new java.io.ByteArrayInputStream("<bytes/>".getBytes("UTF-8")));
        System.out.println(parser.parse(input).getDocumentElement().getNodeName());
        try { ls.createLSParser(DOMImplementationLS.MODE_ASYNCHRONOUS, null); }
        catch (DOMException e) { System.out.println(e.code); }
        Document doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().newDocument();
        Element root = doc.createElement("p");
        Element child = doc.createElement("c");
        doc.appendChild(root);
        root.appendChild(child);
        DocumentEvent events = (DocumentEvent)doc;
        EventTarget parent = (EventTarget)root;
        EventTarget target = (EventTarget)child;
        Event event = events.createEvent("Events");
        try { target.dispatchEvent(event); } catch (EventException e) { System.out.println(e.code); }
        try { events.createEvent("MouseEvents"); } catch (DOMException e) { System.out.println(e.code); }
        EventListener listener = DomServicesProbe::log;
        parent.addEventListener("check", listener, true);
        parent.addEventListener("check", listener, false);
        target.addEventListener("check", listener, false);
        target.addEventListener("check", listener, false);
        EventListener cancel = e -> e.preventDefault();
        target.addEventListener("check", cancel, false);
        event.initEvent("check", true, true);
        System.out.println(event.getBubbles() + " " + event.getCancelable() + " " + (event.getTimeStamp() > 0));
        System.out.println(target.dispatchEvent(event));
        target.removeEventListener("check", cancel, false);
        System.out.println(target.dispatchEvent(event));
        parent.addEventListener("check", e -> e.stopPropagation(), true);
        System.out.println(target.dispatchEvent(event));
        EventListener removed = e -> System.out.println("removed");
        EventListener added = e -> System.out.println("added");
        target.addEventListener("modify", e -> {
            System.out.println("modify");
            target.removeEventListener("modify", removed, false);
            target.addEventListener("modify", added, false);
        }, false);
        target.addEventListener("modify", removed, false);
        target.addEventListener("modify", e -> {
            System.out.println("last");
            throw new RuntimeException();
        }, false);
        event.initEvent("modify", false, false);
        target.dispatchEvent(event);
        target.dispatchEvent(event);
        MutationEvent change = (MutationEvent)events.createEvent("MutationEvents");
        change.initMutationEvent("custom", true, false, root, "old", "new", "id", MutationEvent.MODIFICATION);
        System.out.println(change.getType() + change.getRelatedNode().getNodeName() + change.getPrevValue()
            + change.getNewValue() + change.getAttrName() + change.getAttrChange());
    }
}
