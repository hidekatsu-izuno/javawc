import java.awt.color.ColorSpace;
import java.awt.color.ICC_Profile;
import java.io.*;
import java.util.Arrays;

public class IccSerialProbe {
    public static void main(String[] args) throws Exception {
        int[] spaces = {ColorSpace.CS_sRGB, ColorSpace.CS_GRAY, ColorSpace.CS_CIEXYZ,
                        ColorSpace.CS_LINEAR_RGB, ColorSpace.CS_PYCC};
        if (args[0].equals("write")) {
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[1]))) {
                for (int id : spaces) {
                    ICC_Profile builtin = ICC_Profile.getInstance(id);
                    ICC_Profile copy = ICC_Profile.getInstance(builtin.getData());
                    out.writeObject(builtin);
                    out.writeObject(copy);
                    out.writeObject(copy);
                }
            }
        } else {
            try (ObjectInputStream in = new ObjectInputStream(new FileInputStream(args[1]))) {
                for (int id : spaces) {
                    ICC_Profile builtin = ICC_Profile.getInstance(id);
                    if (in.readObject() != builtin) throw new AssertionError("singleton");
                    ICC_Profile copy = (ICC_Profile)in.readObject();
                    if (copy == builtin || copy != in.readObject()) throw new AssertionError("identity");
                    if (!Arrays.equals(copy.getData(), builtin.getData())) throw new AssertionError("data");
                    System.out.println(copy.getClass().getName());
                }
            }
        }
    }
}
