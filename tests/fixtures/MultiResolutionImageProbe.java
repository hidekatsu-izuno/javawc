import java.awt.Image;
import java.awt.image.BaseMultiResolutionImage;
import java.awt.image.BufferedImage;
import java.awt.image.MultiResolutionImage;
import java.util.List;

public class MultiResolutionImageProbe {
    static Image image(int width, int height) {
        return new BufferedImage(width, height, BufferedImage.TYPE_INT_ARGB);
    }

    static void invalid(Runnable run) {
        try {
            run.run();
            throw new AssertionError();
        } catch (RuntimeException e) {
            System.out.println(e.getClass().getName() + " " + e.getMessage());
        }
    }

    public static void main(String[] args) {
        Image a = image(3, 8), b = image(8, 4), c = image(10, 10);
        Image[] variants = {a, b, c};
        BaseMultiResolutionImage base = new BaseMultiResolutionImage(1, variants);
        variants[0] = c;
        MultiResolutionImage multi = base;
        System.out.println(base.getWidth(null) + "x" + base.getHeight(null));
        System.out.println(base.getProperty("missing", null) == Image.UndefinedProperty);
        System.out.println(base.getSource() != null);
        List<Image> list = multi.getResolutionVariants();
        System.out.println(list.size() + " " + (list.get(0) == a));
        System.out.println(multi.getResolutionVariant(3, 8) == a);
        System.out.println(multi.getResolutionVariant(3.01, 4) == b);
        System.out.println(multi.getResolutionVariant(5, 5) == c);
        System.out.println(new BaseMultiResolutionImage(c, a).getResolutionVariant(20, 20) == a);
        invalid(() -> list.add(b));
        invalid(() -> base.getGraphics());
        invalid(() -> new BaseMultiResolutionImage());
        invalid(() -> new BaseMultiResolutionImage(-1, a));
        invalid(() -> new BaseMultiResolutionImage(a, null));
        invalid(() -> multi.getResolutionVariant(0, 3));
        invalid(() -> multi.getResolutionVariant(Double.NaN, 2));
        invalid(() -> multi.getResolutionVariant(12, Double.POSITIVE_INFINITY));
    }
}
