import java.awt.image.BufferedImage;
import java.io.IOException;
import java.util.*;
import javax.imageio.*;
import javax.imageio.event.*;
import javax.imageio.metadata.IIOMetadata;

public class ImageEventProbe extends ImageReader implements IIOReadProgressListener {
    ImageEventProbe() { super(null); }
    public int getNumImages(boolean search) { return 1; }
    public int getWidth(int index) { return 2; }
    public int getHeight(int index) { return 3; }
    public Iterator<ImageTypeSpecifier> getImageTypes(int index) { return Collections.emptyIterator(); }
    public IIOMetadata getStreamMetadata() { return null; }
    public IIOMetadata getImageMetadata(int index) { return null; }
    public BufferedImage read(int index, ImageReadParam params) {
        processSequenceStarted(index);
        processImageStarted(index);
        processImageProgress(27.5f);
        processThumbnailStarted(index, 1);
        processThumbnailProgress(75);
        processThumbnailComplete();
        processWarningOccurred("warning");
        if (abortRequested()) processReadAborted();
        else processImageComplete();
        processSequenceComplete();
        return null;
    }
    public void sequenceStarted(ImageReader source, int n) { System.out.println("sequence " + n); }
    public void sequenceComplete(ImageReader source) { System.out.println("end"); }
    public void imageStarted(ImageReader source, int n) { System.out.println("image " + n); }
    public void imageProgress(ImageReader source, float progress) { System.out.println(progress); }
    public void imageComplete(ImageReader source) { System.out.println(source == this); }
    public void thumbnailStarted(ImageReader source, int i, int j) { System.out.println(i + "," + j); }
    public void thumbnailProgress(ImageReader source, float v) { System.out.println(v); }
    public void thumbnailComplete(ImageReader source) { System.out.println("thumbnail"); }
    public void readAborted(ImageReader source) { System.out.println("aborted"); }

    static class Writer extends ImageWriter implements IIOWriteProgressListener {
        Writer() { super(null); }
        public IIOMetadata getDefaultStreamMetadata(ImageWriteParam p) { return null; }
        public IIOMetadata getDefaultImageMetadata(ImageTypeSpecifier t, ImageWriteParam p) { return null; }
        public IIOMetadata convertStreamMetadata(IIOMetadata m, ImageWriteParam p) { return null; }
        public IIOMetadata convertImageMetadata(IIOMetadata m, ImageTypeSpecifier t, ImageWriteParam p) { return null; }
        public void write(IIOMetadata m, IIOImage i, ImageWriteParam p) {
            processImageStarted(2);
            processWarningOccurred(2, "note");
            processImageProgress(45);
            processImageComplete();
        }
        public void imageStarted(ImageWriter w, int i) { System.out.println("write " + i); }
        public void imageProgress(ImageWriter w, float f) { System.out.println(f); }
        public void imageComplete(ImageWriter w) { System.out.println(w == this); }
        public void thumbnailStarted(ImageWriter w, int i, int j) {}
        public void thumbnailProgress(ImageWriter w, float f) {}
        public void thumbnailComplete(ImageWriter w) {}
        public void writeAborted(ImageWriter w) {}
    }
    public static void main(String[] args) throws IOException {
        ImageEventProbe reader = new ImageEventProbe();
        reader.addIIOReadProgressListener(reader);
        reader.addIIOReadWarningListener((s,w) -> System.out.println(w));
        reader.read(0);
        reader.abort();
        reader.read(1);
        reader.removeIIOReadProgressListener(reader);
        reader.read(2);
        reader.reset();
        reader.read(3);
        Writer writer = new Writer();
        writer.addIIOWriteProgressListener(writer);
        writer.addIIOWriteWarningListener((w,i,m) -> System.out.println(i + " " + m));
        writer.write(null, null, null);
        writer.reset();
        writer.write(null, null, null);
    }
}
