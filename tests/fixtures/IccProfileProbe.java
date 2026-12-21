import java.awt.color.*;
import java.io.*;
import java.util.Arrays;

public class IccProfileProbe {
    static void check(ICC_Profile original, ICC_Profile copy) {
        System.out.println(original != copy);
        System.out.println(copy.getClass().getName());
        System.out.println(Arrays.equals(original.getData(), copy.getData()));
        System.out.println(new ICC_ColorSpace(copy).getProfile() == copy);
    }

    static void probe(int id, String file) throws IOException {
        ICC_Profile profile = ICC_Profile.getInstance(id);
        byte[] data = profile.getData();
        System.out.println(id + " " + data.length + " " + Arrays.hashCode(data));
        System.out.println(profile.getMajorVersion() + " " + profile.getMinorVersion());
        for (int tag : new int[]{ICC_Profile.icSigHead, ICC_Profile.icSigMediaWhitePointTag,
                ICC_Profile.icSigRedTRCTag, ICC_Profile.icSigRedColorantTag,
                ICC_Profile.icSigGrayTRCTag, 0x12345678}) {
            byte[] values = profile.getData(tag);
            if (values == null) {
                System.out.println("missing");
            } else {
                System.out.println(values.length + " " + Arrays.hashCode(values));
                values[0]++;
                System.out.println(values[0] != profile.getData(tag)[0]);
            }
        }
        check(profile, ICC_Profile.getInstance(data));
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        profile.write(out);
        System.out.println(Arrays.equals(out.toByteArray(), data));
        check(profile, ICC_Profile.getInstance(new ByteArrayInputStream(data)));
        profile.write(file);
        check(profile, ICC_Profile.getInstance(file));
        data[36] = 0;
        System.out.println(profile.getData()[36]);
        try {
            ICC_Profile.getInstance(data);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("invalid profile");
        }
        try {
            ICC_Profile.getInstance(new ByteArrayInputStream(profile.getData(), 0, 128));
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("short profile");
        }
    }

    public static void main(String[] args) throws IOException {
        for (int id : new int[]{ColorSpace.CS_sRGB, ColorSpace.CS_CIEXYZ,
                ColorSpace.CS_GRAY, ColorSpace.CS_LINEAR_RGB, ColorSpace.CS_PYCC}) {
            probe(id, args[0]);
        }
    }
}
