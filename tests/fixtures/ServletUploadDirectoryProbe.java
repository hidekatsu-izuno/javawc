import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import jakarta.servlet.ServletContext;
import jakarta.servlet.ServletException;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import jakarta.servlet.http.Part;

public final class ServletUploadDirectoryProbe extends HttpServlet {
    private File directory() {
        String external = getInitParameter("directory");
        if (external != null) return new File(external);
        File root = (File) getServletContext().getAttribute(ServletContext.TEMPDIR);
        return getServletName().equals("relative") ? new File(root, "uploads") : root;
    }

    @Override
    public void init() {
        if (getServletName().equals("relative")) {
            directory().mkdir();
        }
    }

    @Override
    protected void doPost(HttpServletRequest request, HttpServletResponse response)
            throws IOException, ServletException {
        var out = response.getWriter();
        Part file;
        request.setCharacterEncoding("UTF-8");
        try {
            file = request.getPart("upload");
        } catch (IOException e) {
            out.println("unavailable");
            return;
        }
        String note = request.getParameter("note");
        out.println("note=" + note.length() + ":" + (int) note.charAt(0) + ":"
                + (int) note.charAt(1) + ":" + (int) note.charAt(2)
                + " raw=" + firstByte(request.getPart("note")));
        out.println("size=" + file.getSize() + " name=" + file.getSubmittedFileName());
        File target = new File(directory(), getServletName() + ".bin");
        var first = file.getInputStream();
        var second = file.getInputStream();
        out.println("first=" + first.read());
        if (getServletName().equals("delete")) {
            file.delete();
            out.println("deleted=" + firstByte(file) + ":" + first.read() + ":" + second.read());
            first.close();
            second.close();
            return;
        }
        if (getServletName().equals("retry")) {
            try {
                file.write("absent/target.bin");
                out.println("unexpected success");
            } catch (IOException e) {
                out.println("retry=" + firstByte(file));
            }
        }
        file.write(getServletName().equals("absolute") ? target.getAbsolutePath() : target.getName());
        out.println("after-write=" + firstByte(file));
        file.delete();
        out.println("after-delete=" + firstByte(file));
        out.println("saved=" + target.isFile());
        out.println("retained=" + first.read() + ":" + second.read());
        first.close();
        first.close();
        try {
            out.println("closed=" + first.read());
        } catch (IOException e) {
            out.println("closed=IOException");
        }
        out.println("second=" + second.read() + ":" + second.read());
        second.close();
    }

    private static int firstByte(Part part) {
        try (var stream = part.getInputStream()) {
            return stream.read();
        } catch (IOException e) {
            return -2;
        }
    }

    @Override
    protected void doGet(HttpServletRequest request, HttpServletResponse response) throws IOException {
        var out = response.getWriter();
        File target = new File(directory(), getServletName() + ".bin");
        try (FileInputStream data = new FileInputStream(target)) {
            out.println("bytes=" + data.read() + ":" + data.read() + ":" + data.read() + ":" + data.read());
        }
        out.println("deleted=" + target.delete());
    }
}
