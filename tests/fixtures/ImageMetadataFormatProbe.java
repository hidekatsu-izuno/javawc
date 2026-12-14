import java.util.Arrays;
import java.util.Locale;
import javax.imageio.ImageTypeSpecifier;
import javax.imageio.metadata.*;

public class ImageMetadataFormatProbe extends IIOMetadataFormatImpl {
    public ImageMetadataFormatProbe() {
        super("root", CHILD_POLICY_SOME);
        addElement("entry", "root", 1, 5);
        addElement("child", "entry", CHILD_POLICY_EMPTY);
        addBooleanAttribute("entry", "visible", true, false);
        addAttribute("entry", "color", DATATYPE_STRING, true, "r", Arrays.asList("r", "g", "b"));
        addAttribute("entry", "depth", DATATYPE_INTEGER, false, "8", "1", "16", true, false);
        addAttribute("entry", "samples", DATATYPE_FLOAT, false, 2, 6);
        addObjectValue("child", Integer.class, 10, 5, 12, true, true);
        addObjectValue("entry", String.class, false, "two", Arrays.asList("one", "two"));
    }
    public boolean canNodeAppear(String name, ImageTypeSpecifier type) { return true; }
    public static void main(String[] args) {
        ImageMetadataFormatProbe f = new ImageMetadataFormatProbe();
        System.out.println(f.getRootName() + " " + f.getResourceBaseName());
        System.out.println(Arrays.toString(f.getChildNames("root")) + " " + f.getChildNames("child"));
        System.out.println(f.getElementMinChildren("entry") + " " + f.getElementMaxChildren("entry"));
        for (String name : f.getAttributeNames("entry")) {
            System.out.println(name + " " + f.getAttributeValueType("entry", name) + " " + f.getAttributeDataType("entry", name)
                + " " + f.isAttributeRequired("entry", name) + " " + f.getAttributeDefaultValue("entry", name));
        }
        System.out.println(Arrays.toString(f.getAttributeEnumerations("entry", "visible")));
        System.out.println(Arrays.toString(f.getAttributeEnumerations("entry", "color")));
        System.out.println(f.getAttributeMinValue("entry", "depth") + " " + f.getAttributeMaxValue("entry", "depth"));
        System.out.println(f.getAttributeListMinLength("entry", "samples") + " " + f.getAttributeListMaxLength("entry", "samples"));
        System.out.println(f.getObjectValueType("root") + " " + f.getObjectClass("entry").getName());
        System.out.println(f.getObjectDefaultValue("entry") + " " + Arrays.toString(f.getObjectEnumerations("entry")));
        System.out.println(f.getObjectMinValue("child") + " " + f.getObjectMaxValue("child") + " " + f.getObjectValueType("child"));
        f.removeAttribute("entry", "depth");
        f.removeObjectValue("child");
        f.removeElement("child");
        System.out.println(f.getAttributeNames("entry").length + " " + f.getChildNames("entry").length);
        try { f.getChildPolicy("child"); } catch (IllegalArgumentException e) { System.out.println("removed"); }
        IIOMetadataFormat std = getStandardFormatInstance();
        System.out.println(std == getStandardFormatInstance());
        System.out.println(std.getRootName() + " " + Arrays.toString(std.getChildNames(std.getRootName())));
        System.out.println(Arrays.toString(std.getAttributeNames("PaletteEntry")));
        System.out.println(std.getAttributeEnumerations("ColorSpaceType", "name").length);
        System.out.println(std.getElementDescription("Chroma", Locale.ROOT));
        System.out.println(std.getAttributeMinValue("ImageCreationTime", "month") + " " + std.getAttributeMaxValue("ImageCreationTime", "month"));
    }
}
