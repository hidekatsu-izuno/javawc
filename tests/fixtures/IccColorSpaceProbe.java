import java.awt.color.ColorSpace;
import java.awt.color.ICC_ColorSpace;
import java.awt.color.ICC_Profile;

public class IccColorSpaceProbe {
    static void values(int src, int dst, float[] result) {
        int n = dst == ColorSpace.CS_GRAY ? 1 : 3;
        if (result.length != n) throw new AssertionError();
        for (float v : result) {
            if (!(v >= 0 && v <= (dst == ColorSpace.CS_CIEXYZ ? 1.9999695f : 1f)))
                throw new AssertionError();
            System.out.println(src + " " + dst + " " +
                    Math.round(v * (dst == ColorSpace.CS_CIEXYZ ? 32768f : 65535f)));
        }
    }

    static void check(int id) {
        ColorSpace space = ColorSpace.getInstance(id);
        ICC_ColorSpace explicit = new ICC_ColorSpace(ICC_Profile.getInstance(id));
        int rgb = ColorSpace.CS_sRGB;
        int xyz = ColorSpace.CS_CIEXYZ;
        for (float[] v : new float[][]{{0, 0, 0}, {1, 1, 1}, {1, 0, 0}, {0, 1, 0},
                {0, 0, 1}, {0.003f, 0.02f, 0.04f}, {0.503f, 0.237f, 0.81f},
                {0.875f, 0.625f, 0.125f}, {0.2f, 0.4f, 0.6f}}) {
            float[] nativeValues = id == ColorSpace.CS_GRAY ? new float[]{v[0]} : v;
            values(id, rgb, space.toRGB(nativeValues));
            values(id, xyz, explicit.toCIEXYZ(nativeValues));
            values(rgb, id, explicit.fromRGB(v));
            values(xyz, id, space.fromCIEXYZ(v));
        }
        try {
            space.toRGB(new float[space.getNumComponents() - 1]);
            throw new AssertionError();
        } catch (ArrayIndexOutOfBoundsException expected) {}
        try {
            explicit.fromCIEXYZ(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        float[] data = {0.25f, 0.5f, 0.75f};
        if (space.fromRGB(data) == data || data[0] != 0.25f) throw new AssertionError();
    }

    public static void main(String[] args) {
        check(ColorSpace.CS_sRGB);
        check(ColorSpace.CS_LINEAR_RGB);
        check(ColorSpace.CS_GRAY);
        check(ColorSpace.CS_CIEXYZ);
        check(ColorSpace.CS_PYCC);
    }
}
