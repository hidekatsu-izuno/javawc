import java.awt.Transparency;
import java.awt.color.*;
import java.awt.image.*;
import java.util.Arrays;

public class IccOperatorProbe {
    static ICC_Profile copy(int id) {
        return ICC_Profile.getInstance(ICC_Profile.getInstance(id).getData());
    }

    static void show(Raster raster) {
        System.out.println(Arrays.toString(raster.getPixels(raster.getMinX(), raster.getMinY(),
                raster.getWidth(), raster.getHeight(), (int[])null)));
    }

    static BufferedImage image(ICC_Profile profile) {
        ColorModel m = new ComponentColorModel(new ICC_ColorSpace(profile), true, false,
                Transparency.TRANSLUCENT, DataBuffer.TYPE_BYTE);
        return new BufferedImage(m, m.createCompatibleWritableRaster(3, 2), false, null);
    }

    static void check(ICC_Profile target) {
        ICC_Profile source = ICC_Profile.getInstance(ColorSpace.CS_sRGB);
        ICC_Profile[] profiles = {source, target};
        ColorConvertOp op = new ColorConvertOp(profiles, null);
        profiles[1] = source;
        BufferedImage rgb = new BufferedImage(3, 2, BufferedImage.TYPE_INT_ARGB);
        rgb.setRGB(0,0,3,2,new int[]{0xff4080c0,0x80502d20,0xffa0c060,
            0xff8040a0,0xffbe8040,0xff4490cc},0,3);
        BufferedImage dst = op.filter(rgb, null);
        System.out.println(((ICC_ColorSpace)dst.getColorModel().getColorSpace()).getProfile() == target);
        show(dst.getRaster());
        BufferedImage explicit = image(target);
        new ColorConvertOp(null).filter(rgb, explicit);
        show(explicit.getRaster());
        BufferedImage back = new BufferedImage(3,2,BufferedImage.TYPE_INT_ARGB);
        new ColorConvertOp(null).filter(explicit, back);
        show(back.getRaster());

        ColorConvertOp pair = new ColorConvertOp(ColorSpace.getInstance(ColorSpace.CS_sRGB),
                new ICC_ColorSpace(target), null);
        System.out.println(pair.getICC_Profiles() == null);
        BufferedImage plain = new BufferedImage(3,2,BufferedImage.TYPE_INT_RGB);
        plain.setRGB(0,0,3,2,rgb.getRGB(0,0,3,2,null,0,3),0,3);
        Raster translated = plain.getRaster().createTranslatedChild(5, -2);
        WritableRaster out = pair.filter(translated, null);
        show(out);
        show(op.filter(translated, null));
        show(new ColorConvertOp(new ICC_Profile[]{target,source},null).filter(out,null));
    }

    public static void main(String[] args) {
        ICC_Profile rgb = copy(ColorSpace.CS_sRGB);
        byte[] red = rgb.getData(ICC_Profile.icSigRedColorantTag);
        rgb.setData(ICC_Profile.icSigRedColorantTag,rgb.getData(ICC_Profile.icSigBlueColorantTag));
        rgb.setData(ICC_Profile.icSigBlueColorantTag,red);
        check(rgb);
        ICC_Profile gray = copy(ColorSpace.CS_GRAY);
        gray.setData(ICC_Profile.icSigGrayTRCTag,new byte[]{99,117,114,118,0,0,0,0,0,0,0,1,2,0});
        check(gray);

        ICC_Profile standard = ICC_Profile.getInstance(ColorSpace.CS_sRGB);
        BufferedImage src = new BufferedImage(3,2,BufferedImage.TYPE_INT_ARGB_PRE);
        src.setRGB(0,0,3,2,new int[]{0xff4080c0,0x80502d20,0xffa0c060,
                0xff8040a0,0xffbe8040,0xff4490cc},0,3);
        BufferedImage premultiplied = new ColorConvertOp(new ICC_ColorSpace(rgb),null).filter(src,null);
        System.out.println(premultiplied.isAlphaPremultiplied());
        show(premultiplied.getRaster());
        alphaGrid(rgb);
        ColorConvertOp chain = new ColorConvertOp(new ICC_Profile[]{rgb,gray,standard}, null);
        BufferedImage intermediate = chain.filter(imageWithPixels(rgb),null);
        show(intermediate.getRaster());
    }

    // Every valid pair of an 8-bit premultiplied component and its alpha.
    static void alphaGrid(ICC_Profile profile) {
        BufferedImage src = new BufferedImage(256, 256, BufferedImage.TYPE_INT_ARGB_PRE);
        int[] samples = new int[256 * 256 * 4];
        for (int a = 0; a < 256; a++) {
            for (int v = 0; v <= a; v++) {
                int pos = (a * 256 + v) * 4;
                samples[pos] = samples[pos + 1] = samples[pos + 2] = v;
                samples[pos + 3] = a;
            }
        }
        src.getRaster().setPixels(0, 0, 256, 256, samples);
        BufferedImage result = new ColorConvertOp(new ICC_ColorSpace(profile), null).filter(src, null);
        result.getRaster().getPixels(0, 0, 256, 256, samples);
        int mismatch = 0;
        for (int a = 1; a < 256; a++) {
            int fixed = a * 257 + (a >= 128 ? 1 : 0);
            for (int v = 0; v <= a; v++) {
                int straight = (int)Math.min(65535L, ((long)v * 257 << 16) / fixed) & 255;
                int expected = (straight * a + 127) / 255;
                int pos = (a * 256 + v) * 4;
                for (int i = 0; i < 3; i++) {
                    if (samples[pos+i] != expected && mismatch++ < 10)
                        System.out.println(a + " " + v + " " + i + " " + straight + " " + expected + " " + samples[pos+i]);
                }
            }
        }
        System.out.println(mismatch);
        System.out.println(Arrays.hashCode(samples));
    }

    static BufferedImage imageWithPixels(ICC_Profile rgb) {
        BufferedImage result = image(rgb);
        result.setRGB(0,0,3,2,new int[]{0xff4080c0,0x80502d20,0xffa0c060,
                0xff8040a0,0xffbe8040,0xff4490cc},0,3);
        return result;
    }
}
