import java.awt.color.*;
import java.util.Arrays;

public class IccEditProbe {
    static final int HEAD = ICC_Profile.icSigHead;

    static void check(int id) {
        ICC_Profile original = ICC_Profile.getInstance(id);
        byte[] h = original.getData(HEAD);
        try {
            original.setData(HEAD, h);
            System.out.println("editable");
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
        byte[] input = original.getData();
        ICC_Profile p = ICC_Profile.getInstance(input);
        input[36] = 0;
        h[67] = 2;
        p.setData(HEAD, h);
        h[67] = 3;
        System.out.println(p.getData(HEAD)[67]);
        System.out.println(original.getData(HEAD)[67]);
        System.out.println(ICC_Profile.getInstance(p.getData()).getData(HEAD)[67]);
        byte[] text = {116,101,120,116,0,0,0,0,65,66,67,0};
        p.setData(ICC_Profile.icSigCopyrightTag, text);
        text[8] = 90;
        System.out.println(Arrays.toString(p.getData(ICC_Profile.icSigCopyrightTag)));
        System.out.println(p.getData().length);
        byte[] xyz = p.getData(ICC_Profile.icSigMediaWhitePointTag);
        xyz[11] = 1;
        p.setData(ICC_Profile.icSigMediaWhitePointTag, xyz);
        ICC_Profile copy = ICC_Profile.getInstance(p.getData());
        System.out.println(Arrays.equals(xyz, copy.getData(ICC_Profile.icSigMediaWhitePointTag)));
        byte[] gamma = {99,117,114,118,0,0,0,0,0,0,0,1,2,0};
        if (p instanceof ICC_ProfileGray) {
            ICC_ProfileGray gray = (ICC_ProfileGray)p;
            System.out.println((int)(gray.getMediaWhitePoint()[0]*65536));
            gray.setData(ICC_Profile.icSigGrayTRCTag,gamma);
            System.out.println((int)gray.getGamma());
        } else {
            ICC_ProfileRGB rgb = (ICC_ProfileRGB)p;
            System.out.println((int)(rgb.getMediaWhitePoint()[0]*65536));
            System.out.println((int)(rgb.getMatrix()[1][2]*65536));
            if (id == ColorSpace.CS_sRGB) {
                System.out.println(Arrays.hashCode(rgb.getTRC(0)));
            }
            rgb.setData(ICC_Profile.icSigRedTRCTag,gamma);
            System.out.println((int)rgb.getGamma(0));
            System.out.println((int)((ICC_ProfileRGB)ICC_Profile.getInstance(rgb.getData())).getGamma(0));
        }
        try {
            p.setData(0x74657374, text);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid tag");
        }
    }

    public static void main(String[] args) {
        check(ColorSpace.CS_sRGB);
        check(ColorSpace.CS_GRAY);
        check(ColorSpace.CS_LINEAR_RGB);
    }
}
