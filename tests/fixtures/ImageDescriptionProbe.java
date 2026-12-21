import java.awt.image.BufferedImage;

public class ImageDescriptionProbe {
    static class Custom extends BufferedImage {
        Custom() { super(3, 2, TYPE_INT_ARGB); }
        public int hashCode() { return 0x9876abcd; }
    }
    static void check(BufferedImage image) {
        String expected = "BufferedImage@" + Integer.toHexString(image.hashCode())
            + ": type = " + image.getType() + " " + image.getColorModel() + " " + image.getRaster();
        if (!expected.equals(image.toString())) throw new AssertionError(image.toString());
        System.out.println(image.getType() + " " + image.getRaster());
    }
    public static void main(String[] args) {
        System.out.println(new Custom().toString());
        for (int type = 1; type <= 13; type++) {
            BufferedImage image = new BufferedImage(8, 5, type);
            check(image);
            check(image.getSubimage(2, 1, 4, 3));
        }
    }
}
