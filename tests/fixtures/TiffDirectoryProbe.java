import javax.imageio.plugins.tiff.*;

public class TiffDirectoryProbe {
    public static void main(String[] args) throws Exception {
        var read = new TIFFImageReadParam();
        var sets = read.getAllowedTagSets();
        System.out.println(read.getReadUnknownTags() + " " + read.getSourceXSubsampling() + " "
                + read.getSourceNumProgressivePasses());
        for (var set : sets) System.out.println(set.getClass().getSimpleName());
        var base = BaselineTIFFTagSet.getInstance();
        read.addAllowedTagSet(base);
        read.removeAllowedTagSet(GeoTIFFTagSet.getInstance());
        read.setReadUnknownTags(true);
        System.out.println(read.getReadUnknownTags() + " " + sets.size());

        var parent = ExifParentTIFFTagSet.getInstance().getTag("ExifIFDPointer");
        var directory = new TIFFDirectory(new TIFFTagSet[] {base}, parent);
        var width = directory.getTag(BaselineTIFFTagSet.TAG_IMAGE_WIDTH);
        var high = new TIFFTag("HighTag", 65535, 1 << TIFFTag.TIFF_SHORT);
        var custom = new TIFFTagSet(java.util.List.of(high));
        directory.addTagSet(custom);
        directory.addTagSet(base);
        System.out.println(directory.getTagSets().length + " " + directory.getTag(65535).getName());
        directory.removeTagSet(custom);
        System.out.println(directory.getTagSets().length + " " + directory.getTag(65535));
        directory.addTIFFField(new TIFFField(high, 5));
        directory.addTIFFField(new TIFFField(width, 20));
        directory.addTIFFField(new TIFFField(width, 30));
        System.out.println(directory.getParentTag().getName() + " " + directory.getNumTIFFFields());
        for (var field : directory.getTIFFFields()) {
            System.out.println(field.getTagNumber() + " " + field.getAsInt(0) + " " + field.hasDirectory());
        }
        var pointer = new TIFFField(parent, TIFFTag.TIFF_LONG, 45L, directory);
        var clone = pointer.clone();
        System.out.println(pointer.hasDirectory() + " " + (clone.getDirectory() != directory) + " "
                + clone.getDirectory().getTIFFField(256).getAsInt(0));
        directory.removeTIFFField(256);
        System.out.println(directory.containsTIFFField(256) + " " + directory.containsTIFFField(65535));
        directory.removeTIFFFields();
        System.out.println(directory.getNumTIFFFields());
    }
}
