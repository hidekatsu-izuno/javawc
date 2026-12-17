// Reference-only reproducer for the standard metadata tree, available since Java 9.
import javax.imageio.metadata.*;
import javax.imageio.plugins.tiff.*;
import org.w3c.dom.Node;

public class OpenJdkTiffIssues {
    static final String FORMAT = "javax_imageio_1.0";
    static final BaselineTIFFTagSet TAGS = BaselineTIFFTagSet.getInstance();
    static TIFFDirectory directory() {
        return new TIFFDirectory(new TIFFTagSet[]{TAGS}, null);
    }
    static void show(Node n) {
        if (n.getNodeName().endsWith("Position") || n.getNodeName().equals("SubimageInterpretation"))
            System.out.println(n.getNodeName() + " " + n.getAttributes().getNamedItem("value").getNodeValue());
        for (Node child = n.getFirstChild(); child != null; child = child.getNextSibling()) show(child);
    }
    public static void main(String[] args) throws Exception {
        TIFFDirectory d = directory();
        d.addTIFFField(new TIFFField(TAGS.getTag(296), 2));
        for (int tag : new int[]{286, 287})
            d.addTIFFField(new TIFFField(TAGS.getTag(tag), TIFFTag.TIFF_RATIONAL, 1, new long[][]{{1, 2}}));
        show(d.getAsMetadata().getAsTree(FORMAT));
        d = directory();
        d.addTIFFField(new TIFFField(TAGS.getTag(254), TIFFTag.TIFF_LONG, 1, new long[]{1}));
        Node tree = d.getAsMetadata().getAsTree(FORMAT);
        show(tree);
        IIOMetadata target = directory().getAsMetadata();
        try {
            target.mergeTree(FORMAT, tree);
            System.out.println("NewSubfileType " + TIFFDirectory.createFromMetadata(target).getTIFFField(254));
        } catch (IllegalArgumentException e) {
            System.out.println(e);
        }
    }
}
