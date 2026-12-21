// Export data resources only. No JDK code is needed at build or run time.
import java.awt.color.ColorSpace;
import java.awt.color.ICC_Profile;
import java.nio.file.Files;
import java.nio.file.Path;

public class IccProfiles {
    public static void main(String[] args) throws Exception {
        Path folder = Files.createDirectories(Path.of(args[0]));
        for (int id : new int[]{ColorSpace.CS_sRGB, ColorSpace.CS_CIEXYZ,
                ColorSpace.CS_PYCC, ColorSpace.CS_GRAY, ColorSpace.CS_LINEAR_RGB}) {
            Files.write(folder.resolve(id + ".icc"), ICC_Profile.getInstance(id).getData());
        }
    }
}
