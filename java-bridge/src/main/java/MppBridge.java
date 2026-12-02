import java.io.File;

import org.mpxj.ProjectFile;
import org.mpxj.reader.UniversalProjectReader;
import org.mpxj.writer.FileFormat;
import org.mpxj.writer.UniversalProjectWriter;

/**
 * MPP bridge: reads binary MPP (and other formats) through MPXJ and converts to
 * MS Project XML (MSPDI).
 *
 * Usage: MppBridge &lt;input&gt; &lt;output&gt; &lt;xml|json|mpx&gt;
 *
 * IMPORTANT: MPXJ can READ MPP but cannot WRITE it. Microsoft never published the
 * MPP format and MPXJ removed its experimental writer years ago. Writing a real
 * .mpp therefore requires Microsoft Project itself (COM automation) or a
 * commercial library such as Aspose.Tasks.
 */
public final class MppBridge {

    public static void main(String[] args) throws Exception {
        if (args.length < 3) {
            System.err.println("usage: MppBridge <input> <output> <xml|json|mpx>");
            System.exit(2);
        }

        File input = new File(args[0]);
        File output = new File(args[1]);
        String format = args[2].toLowerCase();

        if (!input.exists()) {
            System.err.println("input not found: " + input.getAbsolutePath());
            System.exit(3);
        }

        ProjectFile project = new UniversalProjectReader().read(input);
        if (project == null) {
            System.err.println("MPXJ could not read: " + input.getAbsolutePath());
            System.exit(4);
        }

        FileFormat fileFormat;
        switch (format) {
            case "xml":
            case "mspdi":
                fileFormat = FileFormat.MSPDI;
                break;
            case "json":
                fileFormat = FileFormat.JSON;
                break;
            case "mpx":
                fileFormat = FileFormat.MPX;
                break;
            case "mpp":
                System.err.println(
                    "MPXJ cannot write MPP. Use Microsoft Project COM automation "
                        + "(scripts/export-mpp.ps1) or export MSPDI XML instead.");
                System.exit(6);
                return;
            default:
                System.err.println("unsupported format: " + format);
                System.exit(5);
                return;
        }

        new UniversalProjectWriter(fileFormat).write(project, output);

        System.out.println("OK " + output.getAbsolutePath() + " " + output.length() + " bytes");
    }
}
