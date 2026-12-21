import java.awt.Rectangle;
import java.awt.color.ColorSpace;
import java.awt.color.ICC_ColorSpace;
import java.awt.color.ICC_Profile;
import java.awt.color.ICC_ProfileGray;
import java.awt.color.ICC_ProfileRGB;
import java.awt.color.ProfileDataException;
import java.awt.geom.Rectangle2D;
import java.awt.image.DataBuffer;
import java.awt.image.Kernel;
import java.util.Arrays;

public class DesktopTypesProbe {
    static void show(Rectangle2D r) {
        System.out.println(r.getMinX() + "," + r.getMinY() + ":" + r.getMaxX() + "," + r.getMaxY()
                + " center " + r.getCenterX() + "," + r.getCenterY());
    }

    public static void main(String[] args) {
        System.out.println(new java.awt.color.CMMException("conversion").getMessage());
        System.out.println(new java.awt.color.ProfileDataException("profile").getMessage());
        for (int id : new int[]{ColorSpace.CS_sRGB, ColorSpace.CS_LINEAR_RGB,
                ColorSpace.CS_GRAY, ColorSpace.CS_CIEXYZ, ColorSpace.CS_PYCC}) {
            ICC_Profile profile = ICC_Profile.getInstance(id);
            System.out.println(profile.getPCSType() + " " + profile.getProfileClass());
            if (profile instanceof ICC_ProfileGray) {
                ICC_ProfileGray gray = (ICC_ProfileGray)profile;
                System.out.println(gray.getGamma() + " " + Arrays.toString(gray.getMediaWhitePoint()));
                try { gray.getTRC(); throw new AssertionError(); }
                catch (ProfileDataException expected) { System.out.println(expected.getMessage()); }
            }
            if (profile instanceof ICC_ProfileRGB) {
                ICC_ProfileRGB rgb = (ICC_ProfileRGB)profile;
                System.out.println(Arrays.toString(rgb.getMediaWhitePoint()));
                for (float[] row : rgb.getMatrix()) System.out.println(Arrays.toString(row));
                for (int c = 0; c < 3; c++) {
                    try { System.out.println(rgb.getGamma(c)); }
                    catch (ProfileDataException expected) { System.out.println(expected.getMessage()); }
                    try {
                        short[] table = rgb.getTRC(c);
                        System.out.println(table.length + " " + Arrays.hashCode(table));
                        table[0] = -1;
                        if (rgb.getTRC(c)[0] != 0) throw new AssertionError();
                    } catch (ProfileDataException expected) { System.out.println(expected.getMessage()); }
                }
                try { rgb.getGamma(3); throw new AssertionError(); }
                catch (IllegalArgumentException expected) { System.out.println(expected.getMessage()); }
            }
            ICC_ColorSpace space = new ICC_ColorSpace(profile);
            System.out.println(profile.getClass().getName() + " " + profile.getNumComponents() + " "
                    + profile.getColorSpaceType() + " " + space.getType() + " " + space.isCS_sRGB()
                    + " " + (profile == space.getProfile()) + " "
                    + (profile == ((ICC_ColorSpace) ColorSpace.getInstance(id)).getProfile()));
        }

        Rectangle2D a = new Rectangle2D.Double();
        a.setFrameFromDiagonal(12.5, -1, -3, 8.25);
        Rectangle2D b = new Rectangle2D.Float();
        b.setFrameFromCenter(6, 6, 9.25, 1);
        show(a);
        show(b);
        Rectangle2D snapshot = a.getFrame();
        Rectangle2D.intersect(a, b, a);
        show(a);
        Rectangle2D.union(snapshot, b, b);
        show(b);
        Rectangle dest = new Rectangle();
        dest.setFrame(snapshot);
        show(dest);
        a.setRect(b);
        show(a);
        b.setFrame(100, 100, 1, 1);
        Rectangle2D.intersect(a, b, b);
        show(b);

        for (int i = 0; i <= DataBuffer.TYPE_DOUBLE; i++) System.out.println(DataBuffer.getDataTypeSize(i));
        try { DataBuffer.getDataTypeSize(DataBuffer.TYPE_UNDEFINED); }
        catch (IllegalArgumentException expected) { System.out.println("bad type"); }
        float[] input = {1, 2, 3, 4, 5, 6, 7};
        Kernel k = new Kernel(2, 3, input);
        input[0] = 100;
        System.out.println(k.getWidth() + "," + k.getHeight() + " " + k.getXOrigin() + "," + k.getYOrigin());
        float[] copy = k.getKernelData(null);
        System.out.println(Arrays.toString(copy));
        copy[1] = -1;
        Kernel other = (Kernel)k.clone();
        System.out.println((k != other) + " " + (input == other.getKernelData(input)) + " " + Arrays.toString(input));
        try { k.getKernelData(new float[5]); }
        catch (IllegalArgumentException expected) { System.out.println("short output"); }
        try { new Kernel(4, 2, input); }
        catch (IllegalArgumentException expected) { System.out.println("short input"); }
    }
}
