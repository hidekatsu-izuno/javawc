import java.awt.image.BufferedImage;
import javax.imageio.ImageTypeSpecifier;

public class ImageBandBoundsProbe extends ImageTypeSpecifier {
    private int calls;

    ImageBandBoundsProbe() {
        super(new BufferedImage(1, 1, BufferedImage.TYPE_INT_RGB));
    }

    @Override public int getNumBands() {
        calls++;
        return 1;
    }

    public static void main(String[] args) {
        ImageBandBoundsProbe spec = new ImageBandBoundsProbe();
        for (int index = -1; index <= 1; index++) {
            try {
                System.out.println(spec.getBitsPerBand(index));
            } catch (IllegalArgumentException expected) {
                System.out.println(expected.getMessage());
            }
            System.out.println(spec.calls);
        }
    }
}
