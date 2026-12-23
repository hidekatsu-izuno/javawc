import java.awt.Dimension;
import javax.imageio.*;

public class ImagePluginParamProbe {
    static class Writer extends ImageWriteParam {
        int resets;
        public boolean canWriteTiles() { return true; }
        public boolean canOffsetTiles() { return true; }
        public boolean canWriteProgressive() { return true; }
        public boolean canWriteCompressed() { return true; }
        public String[] getCompressionTypes() { return new String[] {"plugin"}; }
        public void unsetTiling() {
            super.unsetTiling();
            resets++;
        }
    }

    static class Reader extends ImageReadParam implements IIOParamController {
        boolean enabled;
        public boolean canSetSourceRenderSize() { return true; }
        public boolean hasController() { return enabled; }
        public IIOParamController getController() { return this; }
        public boolean activate(IIOParam param) { return param == this; }
    }

    public static void main(String[] args) {
        Writer w = new Writer();
        w.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
        w.setTiling(16, 32, 2, 3);
        System.out.println(w.getTileWidth() + " " + w.getTileHeight() + " " +
                w.getTileGridXOffset() + " " + w.getTileGridYOffset());
        w.setTilingMode(ImageWriteParam.MODE_EXPLICIT);
        System.out.println(w.resets);
        try { w.getTileWidth(); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        w.setProgressiveMode(ImageWriteParam.MODE_DEFAULT);
        System.out.println(w.getProgressiveMode());
        w.setCompressionMode(ImageWriteParam.MODE_EXPLICIT);
        try { w.getCompressionQuality(); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        w.setCompressionType("plugin");
        w.setCompressionQuality(0.5f);
        System.out.println(w.getLocalizedCompressionTypeName() + " " + w.getCompressionQuality());
        Reader r = new Reader();
        r.setSourceRenderSize(new Dimension(10, 20));
        System.out.println(r.getSourceRenderSize().height);
        try { r.activateController(); }
        catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        r.enabled = true;
        System.out.println(r.activateController());
    }
}
