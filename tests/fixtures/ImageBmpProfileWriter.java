// Reference-side data only. Use the JDK's own linear RGB profile to
// distinguish color conversion from interpreting the same bytes as sRGB.
import java.awt.color.ColorSpace;
import java.awt.color.ICC_Profile;

public class ImageBmpProfileWriter {
    public static void main(String[] args) throws Exception {
        ICC_Profile.getInstance(ColorSpace.CS_LINEAR_RGB).write("linear.icc");
    }
}
