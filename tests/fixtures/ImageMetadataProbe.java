import java.util.Arrays;
import javax.imageio.ImageTypeSpecifier;
import javax.imageio.metadata.*;
import org.w3c.dom.Node;

public class ImageMetadataProbe extends IIOMetadata {
    public static class SampleFormat extends IIOMetadataFormatImpl {
        private SampleFormat() { super("sample", CHILD_POLICY_EMPTY); }
        public static IIOMetadataFormat getInstance() { return new SampleFormat(); }
        public boolean canNodeAppear(String name, ImageTypeSpecifier type) { return "sample".equals(name); }
    }

    int updates;
    ImageMetadataProbe(String[] extras) {
        super(true, "sample", SampleFormat.class.getName(), extras, new String[]{"ExtraFormat"});
    }
    public boolean isReadOnly() { return false; }
    public Node getAsTree(String format) { return getStandardTree(); }
    protected IIOMetadataNode getStandardChromaNode() { return new IIOMetadataNode("Chroma"); }
    protected IIOMetadataNode getStandardTextNode() { return new IIOMetadataNode("Text"); }
    public void mergeTree(String format, Node root) { updates += root.getChildNodes().getLength(); }
    public void reset() { updates = 0; }
    public static void main(String[] args) throws Exception {
        String[] extras = {"extra"};
        ImageMetadataProbe m = new ImageMetadataProbe(extras);
        extras[0] = "changed";
        m.getExtraMetadataFormatNames()[0] = "changed";
        System.out.println(Arrays.toString(m.getMetadataFormatNames()));
        System.out.println(m.nativeMetadataFormatName + " " + m.extraMetadataFormatNames[0]);
        System.out.println(m.hasController());
        try { m.activateController(); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        m.setController(value -> value == m);
        System.out.println(m.hasController() + " " + m.activateController());
        Node root = m.getAsTree("javax_imageio_1.0");
        System.out.println(root.getNodeName() + " " + root.getFirstChild().getNodeName() + " " + root.getLastChild().getNodeName());
        m.mergeTree("x", root);
        m.setFromTree("x", root);
        System.out.println(m.updates);
        System.out.println(m.getMetadataFormat("javax_imageio_1.0").getRootName());
        System.out.println(m.getMetadataFormat("sample").getRootName());
        try { m.getMetadataFormat("absent"); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
    }
}
