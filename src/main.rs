use std::env;
use std::ffi::OsStr;
use std::fs::File;
use std::fs::{create_dir_all, remove_dir};
use std::io::prelude::*;
use std::io::BufReader;
use std::path::Path;
use std::str;

#[derive(Debug)]
struct Xi {
    signature: String,
    name: String,
    tracker_name: String,
    version: u16,
    sample_map: Vec<u8>,
    volume_envelope: Vec<u16>,
    pan_envelope: Vec<u16>,
    volume_point_count: u8,
    pan_point_count: u8,
    volume_sustain: u8,
    volume_loop_start: u8,
    volume_loop_end: u8,
    pan_sustain: u8,
    pan_loop_start: u8,
    pan_loop_end: u8,
    volume_flags: u8,
    pan_flags: u8,
    vibrato_type: u8,
    vibrato_sweep: u8,
    vibrato_depth: u8,
    vibrato_rate: u8,
    volume_fadeout: u16,
    midi_enabled: u8,
    midi_channel: u8,
    midi_program: u16,
    pitch_wheel_range: u16,
    mute_computer: u8,
    reserved: Vec<u8>,
    sample_count: u16,
    xi_samples: Vec<XiSample>,
}

#[derive(Debug)]
struct XiSample {
    length: u32,
    loop_start: u32,
    loop_length: u32,
    volume: u8,
    fine_tune: u8,
    flags: u8,
    pan: u8,
    transpose: u8,
    reserved: u8,
    name: String,
    dpcm_data: Vec<u8>,
}

// https://github.com/milkytracker/MilkyTracker/blob/30c31c548739a076621da2f4f6a3471674c82954/src/milkyplay/AudioDriver_WAVWriter.cpp#L57
fn main() -> Result<(), std::io::Error> {
    let args: Vec<String> = std::env::args().collect();
    for arg in &args[1..] {
        let ext = get_extension_from_filename(arg).to_ascii_lowercase();

        if ext == "xi" {
            extract_samples_from_xi(arg);
        } else if ext == "xm" {
            println!(".xm sample extracting is not implemented");
        } else {
            println!("{} is an unsupported file type", arg);
        }
    }
    return Ok(());
}

fn extract_samples_from_xi(file_path: &str) {
    let f = File::open(file_path).expect("Failed to open file");
    let mut reader = BufReader::new(&f);

    // File Header
    let _signature = read_n_bytes(&mut reader, 21);
    let _name = read_n_bytes(&mut reader, 22);
    let _ = read_n_bytes(&mut reader, 1);
    let _tracker_name = read_n_bytes(&mut reader, 20);
    let _version = read_n_bytes(&mut reader, 2);

    let _ = read_n_bytes(&mut reader, 230);
    let sample_count = read_n_bytes(&mut reader, 2);

    let mut xi_samples: Vec<XiSample> = vec![];

    for _ in 0..u16::from_le_bytes([sample_count[0], sample_count[1]]) {
        let length = read_n_bytes(&mut reader, 4);
        let loop_start = read_n_bytes(&mut reader, 4);
        let loop_length = read_n_bytes(&mut reader, 4);
        let volume = read_n_bytes(&mut reader, 1);
        let fine_tune = read_n_bytes(&mut reader, 1);
        let flags = read_n_bytes(&mut reader, 1);
        let pan = read_n_bytes(&mut reader, 1);
        let transpose = read_n_bytes(&mut reader, 1);
        let reserved = read_n_bytes(&mut reader, 1);
        let name = read_n_bytes(&mut reader, 22);
        let dpcm_data: Vec<u8> = vec![];
        let sample = XiSample {
            length: u32::from_le_bytes([length[0], length[1], length[2], length[3]]),
            loop_start: u32::from_le_bytes([
                loop_start[0],
                loop_start[1],
                loop_start[2],
                loop_start[3],
            ]),
            loop_length: u32::from_le_bytes([
                loop_length[0],
                loop_length[1],
                loop_length[2],
                loop_length[3],
            ]),
            volume: u8::from_le_bytes([volume[0]]),
            fine_tune: u8::from_le_bytes([fine_tune[0]]),
            flags: u8::from_le_bytes([flags[0]]),
            pan: u8::from_le_bytes([pan[0]]),
            transpose: u8::from_le_bytes([transpose[0]]),
            reserved: u8::from_le_bytes([reserved[0]]),
            name: str::from_utf8(&name).ok().unwrap().to_string(),
            dpcm_data,
        };
        xi_samples.push(sample);
    }

    let file_path_split: Vec<_> = file_path.split("/").collect();

    let mut write_path = format!(
        "/{}/{}/{}/{}/samples/",
        file_path_split[1], file_path_split[2], file_path_split[3], file_path_split[4]
    );

    for item in &file_path_split[6..] {
        let dir = item.to_lowercase();
        write_path = write_path + &dir + "/";
    }

    write_path = write_path.replace(".xi", "");
    let _ = create_dir_all(write_path.clone());

    for sample in &xi_samples {
        let mut dpcm_data = read_n_bytes(&mut reader, sample.length.into());
        let mut pcm_data: Vec<i16> = vec![];

        let mut last: i16 = 0;
        for i in (0..dpcm_data.len()).step_by(2) {
            if i + 1 == dpcm_data.len() {
                dpcm_data.push(0);
            }
            let new = i16::from_le_bytes([dpcm_data[i], dpcm_data[i + 1]]);
            last += new;
            pcm_data.push(last);
        }
        let sample_name = &sample.name.trim_matches(char::from(0)).replace("/", "");

        let write_to: String;

        if xi_samples.len() == 1 {
            let _ = remove_dir(write_path.clone());
            write_path.remove(write_path.len() - 1);
            write_to = format!("{write_path}.wav");
        } else {
            write_to = format!("{write_path}{sample_name}.wav");
        }

        let mut f = File::create(write_to).expect("Unable to create file");

        let chunk_size: u32 = 4 + 8 + 16 + 8 + sample.length;

        // RIFF Header
        f.write_all("RIFF".as_bytes())
            .expect("Unable to write data");
        f.write_all(&u32::to_le_bytes(chunk_size))
            .expect("Unable to write data");
        f.write_all("WAVE".as_bytes())
            .expect("Unable to write data");

        // fmt Header
        f.write_all("fmt ".as_bytes())
            .expect("Unable to write data");
        f.write_all(&u32::to_le_bytes(16))
            .expect("Unable to write data");
        f.write_all(&u16::to_le_bytes(1))
            .expect("Unable to write data");
        f.write_all(&u16::to_le_bytes(1))
            .expect("Unable to write data");
        f.write_all(&u32::to_le_bytes(22045))
            .expect("Unable to write data");
        f.write_all(&u32::to_le_bytes(22045 * 1 * 2))
            .expect("Unable to write data");
        f.write_all(&u16::to_le_bytes(2))
            .expect("Unable to write data");
        f.write_all(&u16::to_le_bytes(16))
            .expect("Unable to write data");

        // Data Header
        f.write_all("data".as_bytes())
            .expect("Unable to write data");
        f.write_all(&u32::to_le_bytes(sample.length))
            .expect("Unable to write data");

        for val in pcm_data {
            let bytes = i16::to_le_bytes(val);
            f.write_all(&bytes).expect("Unable to write data");
        }
    }
}

fn get_extension_from_filename(filename: &str) -> &str {
    Path::new(filename)
        .extension()
        .and_then(OsStr::to_str)
        .unwrap()
}

fn read_n_bytes<R>(reader: R, bytes_to_read: u64) -> Vec<u8>
where
    R: Read,
{
    let mut buf = vec![];
    let mut chunk = reader.take(bytes_to_read);

    let n = chunk.read_to_end(&mut buf).expect("Not enough bytes");
    assert_eq!(bytes_to_read as usize, n);
    return buf;
}

fn _legacy_extract_samples_from_xi(path: String) {
    let f = File::open(path).expect("Failed to open file");
    let mut reader = BufReader::new(&f);

    // File Header
    let _signature = read_n_bytes(&mut reader, 21);
    let _name = read_n_bytes(&mut reader, 22);
    let _ = read_n_bytes(&mut reader, 1);
    let _tracker_name = read_n_bytes(&mut reader, 20);
    let _version = read_n_bytes(&mut reader, 2);

    // Instrument Header
    let _sample_map = read_n_bytes(&mut reader, 96);
    let volume_envelope_bytes = read_n_bytes(&mut reader, 48);
    let pan_envelope_bytes = read_n_bytes(&mut reader, 48);
    let _volume_point_count = read_n_bytes(&mut reader, 1);
    let _pan_point_count = read_n_bytes(&mut reader, 1);
    let _volume_sustain = read_n_bytes(&mut reader, 1);
    let _volume_loop_start = read_n_bytes(&mut reader, 1);
    let _volume_loop_end = read_n_bytes(&mut reader, 1);
    let _pan_sustain = read_n_bytes(&mut reader, 1);
    let _pan_loop_start = read_n_bytes(&mut reader, 1);
    let _pan_loop_end = read_n_bytes(&mut reader, 1);
    let _volume_flags = read_n_bytes(&mut reader, 1);
    let _pan_flags = read_n_bytes(&mut reader, 1);
    let _vibrato_type = read_n_bytes(&mut reader, 1);
    let _vibrato_sweep = read_n_bytes(&mut reader, 1);
    let _vibrato_depth = read_n_bytes(&mut reader, 1);
    let _vibrato_rate = read_n_bytes(&mut reader, 1);
    let _volume_fadeout = read_n_bytes(&mut reader, 2);
    let _midi_enabled = read_n_bytes(&mut reader, 1);
    let _midi_channel = read_n_bytes(&mut reader, 1);
    let _midi_program = read_n_bytes(&mut reader, 2);
    let _pitch_wheel_range = read_n_bytes(&mut reader, 2);
    let _mute_computer = read_n_bytes(&mut reader, 1);
    let _reserved = read_n_bytes(&mut reader, 15);
    let sample_count = read_n_bytes(&mut reader, 2);

    let mut volume_envelope: Vec<u16> = vec![];
    let mut pan_envelope: Vec<u16> = vec![];

    for n in (0..48).step_by(2) {
        volume_envelope.push(u16::from_le_bytes([
            volume_envelope_bytes[n],
            volume_envelope_bytes[n + 1],
        ]));
        pan_envelope.push(u16::from_le_bytes([
            pan_envelope_bytes[n],
            pan_envelope_bytes[n + 1],
        ]));
    }

    let mut xi_samples: Vec<XiSample> = vec![];

    for _ in 0..u16::from_le_bytes([sample_count[0], sample_count[1]]) {
        let length = read_n_bytes(&mut reader, 4);
        let loop_start = read_n_bytes(&mut reader, 4);
        let loop_length = read_n_bytes(&mut reader, 4);
        let volume = read_n_bytes(&mut reader, 1);
        let fine_tune = read_n_bytes(&mut reader, 1);
        let flags = read_n_bytes(&mut reader, 1);
        let pan = read_n_bytes(&mut reader, 1);
        let transpose = read_n_bytes(&mut reader, 1);
        let reserved = read_n_bytes(&mut reader, 1);
        let name = read_n_bytes(&mut reader, 22);
        let dpcm_data: Vec<u8> = vec![];
        let sample = XiSample {
            length: u32::from_le_bytes([length[0], length[1], length[2], length[3]]),
            loop_start: u32::from_le_bytes([
                loop_start[0],
                loop_start[1],
                loop_start[2],
                loop_start[3],
            ]),
            loop_length: u32::from_le_bytes([
                loop_length[0],
                loop_length[1],
                loop_length[2],
                loop_length[3],
            ]),
            volume: u8::from_le_bytes([volume[0]]),
            fine_tune: u8::from_le_bytes([fine_tune[0]]),
            flags: u8::from_le_bytes([flags[0]]),
            pan: u8::from_le_bytes([pan[0]]),
            transpose: u8::from_le_bytes([transpose[0]]),
            reserved: u8::from_le_bytes([reserved[0]]),
            name: str::from_utf8(&name).ok().unwrap().to_string(),
            dpcm_data,
        };
        xi_samples.push(sample);
    }

    // let xi = Xi {
    //     signature: str::from_utf8(&signature).ok().unwrap().to_string(),
    //     name: str::from_utf8(&name).ok().unwrap().to_string(),
    //     tracker_name: str::from_utf8(&tracker_name).ok().unwrap().to_string(),
    //     version: u16::from_le_bytes([version[0], version[1]]),
    //     sample_map,
    //     volume_envelope,
    //     pan_envelope,
    //     volume_point_count: u8::from_le_bytes([volume_point_count[0]]),
    //     pan_point_count: u8::from_le_bytes([pan_point_count[0]]),
    //     volume_sustain: u8::from_le_bytes([volume_sustain[0]]),
    //     volume_loop_start: u8::from_le_bytes([volume_loop_start[0]]),
    //     volume_loop_end: u8::from_le_bytes([volume_loop_end[0]]),
    //     pan_sustain: u8::from_le_bytes([pan_sustain[0]]),
    //     pan_loop_start: u8::from_le_bytes([pan_loop_start[0]]),
    //     pan_loop_end: u8::from_le_bytes([pan_loop_end[0]]),
    //     volume_flags: u8::from_le_bytes([volume_flags[0]]),
    //     pan_flags: u8::from_le_bytes([pan_flags[0]]),
    //     vibrato_type: u8::from_le_bytes([vibrato_type[0]]),
    //     vibrato_sweep: u8::from_le_bytes([vibrato_sweep[0]]),
    //     vibrato_depth: u8::from_le_bytes([vibrato_depth[0]]),
    //     vibrato_rate: u8::from_le_bytes([vibrato_rate[0]]),
    //     volume_fadeout: u16::from_le_bytes([volume_fadeout[1], volume_fadeout[0]]),
    //     midi_enabled: u8::from_le_bytes([midi_enabled[0]]),
    //     midi_channel: u8::from_le_bytes([midi_channel[0]]),
    //     midi_program: u16::from_le_bytes([midi_program[0], midi_program[1]]),
    //     pitch_wheel_range: u16::from_le_bytes([pitch_wheel_range[0], pitch_wheel_range[1]]),
    //     mute_computer: u8::from_le_bytes([mute_computer[0]]),
    //     reserved,
    //     sample_count: u16::from_le_bytes([sample_count[0], sample_count[1]]),
    //     xi_samples
    // };
}
