import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.Scanner;

public class ScannerFilesCharsetProbe {
    public static void main(String[] args) throws IOException {
        File wide = new File("wide");
        ScannerFilesProbe.scan(new Scanner(wide, StandardCharsets.UTF_16LE));
        ScannerFilesProbe.scan(new Scanner(wide.toPath(), StandardCharsets.UTF_16LE));
        ScannerFilesProbe.scan(new Scanner(Files.newByteChannel(wide.toPath()), StandardCharsets.UTF_16LE));
    }
}
