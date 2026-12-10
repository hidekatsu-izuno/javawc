import java.io.ByteArrayOutputStream;
import java.io.FileNotFoundException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.ProtocolException;
import java.net.URL;
import java.net.URLConnection;

public class UrlConnectionProbe {
    public static void main(String[] args) throws Exception {
        if (args[0].equals("file")) {
            URL address = new URL(args[1]);
            URLConnection file = address.openConnection();
            System.out.println("file=" + (file.getURL() == address) + "/"
                    + file.getContentLengthLong() + "/" + file.getLastModified());
            System.out.println("contents=" + text(file.getInputStream()));
            return;
        }

        String base = args[1];
        URLConnection metadata = new URL(base + "/resource").openConnection();
        HttpURLConnection head = (HttpURLConnection) metadata;
        head.setRequestMethod("HEAD");
        metadata.setUseCaches(false);
        metadata.setRequestProperty("X-Probe", "first");
        metadata.addRequestProperty("X-Probe", "second");
        System.out.println("request=" + head.getRequestMethod() + "/" + metadata.getUseCaches()
                + "/" + metadata.getRequestProperty("X-Probe") + "/" + head.usingProxy());
        System.out.println("head=" + head.getResponseCode() + "/" + metadata.getContentLengthLong()
                + "/" + metadata.getLastModified() + "/" + metadata.getHeaderField("X-Probe-Reply")
                + "/" + metadata.getContentType());
        System.out.println("headBody=" + text(metadata.getInputStream()));
        try {
            metadata.setUseCaches(true);
            System.out.println("cacheChange=" + metadata.getUseCaches());
        } catch (IllegalStateException expected) {
            System.out.println("cacheChange=" + expected.getMessage());
        }
        head.disconnect();
        head.disconnect();

        HttpURLConnection redirect = (HttpURLConnection) new URL(base + "/redirect").openConnection();
        redirect.setInstanceFollowRedirects(false);
        System.out.println("redirect=" + redirect.getInstanceFollowRedirects() + "/"
                + redirect.getResponseCode() + "/" + redirect.getHeaderField("Location"));
        redirect.disconnect();

        HttpURLConnection followed = (HttpURLConnection) new URL(base + "/redirect").openConnection();
        System.out.println("followed=" + followed.getInstanceFollowRedirects() + "/"
                + followed.getResponseCode() + "/" + text(followed.getInputStream()));
        try {
            followed.setUseCaches(false);
        } catch (IllegalStateException expected) {
            System.out.println("connected=" + expected.getMessage());
        }
        followed.disconnect();

        for (String method : new String[] {"HEAD", "POST"}) {
            HttpURLConnection redirected = (HttpURLConnection)
                    new URL(base + "/see-other").openConnection();
            redirected.setRequestMethod(method);
            System.out.println("redirected=" + method + "/" + redirected.getResponseCode()
                    + "/" + redirected.getRequestMethod() + "/" + redirected.getURL().getPath());
            redirected.disconnect();
        }

        HttpURLConnection missing = (HttpURLConnection) new URL(base + "/missing").openConnection();
        System.out.println("beforeError=" + missing.getErrorStream());
        try {
            missing.getInputStream();
        } catch (FileNotFoundException expected) {
            System.out.println("missing=" + missing.getResponseCode() + "/"
                    + text(missing.getErrorStream()));
        }
        missing.disconnect();

        HttpURLConnection invalid = (HttpURLConnection) new URL(base + "/resource").openConnection();
        try {
            invalid.setRequestMethod("PATCH");
        } catch (ProtocolException expected) {
            System.out.println("method=" + expected.getMessage() + "/" + invalid.getRequestMethod());
        }
    }

    private static String text(InputStream input) throws Exception {
        try (InputStream stream = input) {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            byte[] block = new byte[4];
            int size;
            while ((size = stream.read(block)) != -1) {
                bytes.write(block, 0, size);
            }
            return bytes.toString("UTF-8");
        }
    }
}
