//! Export tools
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExportFormat { ProRes422, ProRes422HQ, ProRes4444, DNxHD, DNxHR, H264, }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportStatus { Idle, Queued, Exporting, Complete, Failed, Cancelled, }

#[derive(Debug, Clone)]
pub struct ExportSettings { pub format: ExportFormat, pub width: u32, pub height: u32, pub fps: f32, pub bitrate_mbps: u32, pub quality: u8, pub colorspace: String, pub alpha_channel: bool, }

#[derive(Debug, Clone)]
pub struct ExportJob { pub id: u32, pub name: String, pub settings: ExportSettings, pub status: ExportStatus, pub progress: f32, pub output_path: String, pub frame_start: u32, pub frame_end: u32, }

pub struct Exporter { jobs: HashMap<u32, ExportJob>, next_job_id: u32, queue: Vec<u32>, }

impl Exporter {
    pub fn new() -> Self { Exporter { jobs: HashMap::new(), next_job_id: 1, queue: Vec::new(), } }

    pub fn create_export_job(&mut self, name: String, format: ExportFormat, output_path: String, frame_start: u32, frame_end: u32, width: u32, height: u32, fps: f32) -> u32 {
        let id = self.next_job_id;
        self.next_job_id += 1;
        let bitrate = match format { ExportFormat::ProRes422 => 500, ExportFormat::ProRes422HQ => 800, ExportFormat::ProRes4444 => 1200, ExportFormat::DNxHD => 440, ExportFormat::DNxHR => 600, ExportFormat::H264 => 50, };
        self.jobs.insert(id, ExportJob { id, name, settings: ExportSettings { format, width, height, fps, bitrate_mbps: bitrate, quality: 90, colorspace: "rec709".to_string(), alpha_channel: false }, status: ExportStatus::Idle, progress: 0.0, output_path, frame_start, frame_end, });
        id
    }

    pub fn get_job(&self, id: u32) -> Option<&ExportJob> { self.jobs.get(&id) }
    pub fn get_job_mut(&mut self, id: u32) -> Option<&mut ExportJob> { self.jobs.get_mut(&id) }
    pub fn queue_job(&mut self, job_id: u32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if j.status == ExportStatus::Idle { j.status = ExportStatus::Queued; self.queue.push(job_id); return true; } } false }
    pub fn start_export(&mut self, job_id: u32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if matches!(j.status, ExportStatus::Idle | ExportStatus::Queued) { j.status = ExportStatus::Exporting; return true; } } false }
    pub fn update_progress(&mut self, job_id: u32, progress: f32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if j.status == ExportStatus::Exporting { j.progress = progress.min(1.0).max(0.0); return true; } } false }
    pub fn complete_job(&mut self, job_id: u32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if j.status == ExportStatus::Exporting { j.status = ExportStatus::Complete; j.progress = 1.0; return true; } } false }
    pub fn fail_job(&mut self, job_id: u32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if j.status == ExportStatus::Exporting { j.status = ExportStatus::Failed; return true; } } false }
    pub fn cancel_job(&mut self, job_id: u32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if matches!(j.status, ExportStatus::Queued | ExportStatus::Exporting) { j.status = ExportStatus::Cancelled; return true; } } false }

    pub fn job_count(&self) -> usize { self.jobs.len() }
    pub fn set_job_quality(&mut self, job_id: u32, quality: u8) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { j.settings.quality = quality.min(100); return true; } false }
    pub fn retry_job(&mut self, job_id: u32) -> bool { if let Some(j) = self.jobs.get_mut(&job_id) { if j.status == ExportStatus::Failed { j.status = ExportStatus::Idle; return true; } } false }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn t1() { let e = Exporter::new(); assert_eq!(e.job_count(), 0); }
    #[test] fn t2() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_eq!(id, 1); }
    #[test] fn t3() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(e.get_job(id).is_some()); }
    #[test] fn t4() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(e.queue_job(id)); }
    #[test] fn t5() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(e.start_export(id)); }
    #[test] fn t6() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.update_progress(id, 0.5); assert_eq!(e.get_job(id).unwrap().progress, 0.5); }
    #[test] fn t7() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.complete_job(id); assert_eq!(e.get_job(id).unwrap().status, ExportStatus::Complete); }
    #[test] fn t8() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.fail_job(id); assert_eq!(e.get_job(id).unwrap().status, ExportStatus::Failed); }
    #[test] fn t9() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.queue_job(id); e.cancel_job(id); assert_eq!(e.get_job(id).unwrap().status, ExportStatus::Cancelled); }
    #[test] fn t10() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.set_job_quality(id, 95); assert_eq!(e.get_job(id).unwrap().settings.quality, 95); }
    #[test] fn t11() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.fail_job(id); e.retry_job(id); assert_eq!(e.get_job(id).unwrap().status, ExportStatus::Idle); }
    #[test] fn t12() { let mut e = Exporter::new(); for i in 1..11 { e.create_export_job(format!("E{}", i), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); } assert_eq!(e.job_count(), 10); }
    #[test] fn t13() { let f = vec![ExportFormat::ProRes422, ExportFormat::ProRes422HQ, ExportFormat::ProRes4444, ExportFormat::DNxHD, ExportFormat::DNxHR, ExportFormat::H264]; assert_eq!(f.len(), 6); }
    #[test] fn t14() { let mut e = Exporter::new(); let i1 = e.create_export_job("E1".to_string(), ExportFormat::ProRes422, "/o/e1.mov".to_string(), 0, 300, 1920, 1080, 24.0); let i2 = e.create_export_job("E2".to_string(), ExportFormat::DNxHR, "/o/e2.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_ne!(i1, i2); }
    #[test] fn t15() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.set_job_quality(id, 150); assert_eq!(e.get_job(id).unwrap().settings.quality, 100); }
    #[test] fn t16() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.update_progress(id, 2.0); assert_eq!(e.get_job(id).unwrap().progress, 1.0); }
    #[test] fn t17() { let mut e = Exporter::new(); e.create_export_job("E1".to_string(), ExportFormat::ProRes422, "/o/e1.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.create_export_job("E2".to_string(), ExportFormat::DNxHR, "/o/e2.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_eq!(e.job_count(), 2); }
    #[test] fn t18() { let mut e = Exporter::new(); let id = e.create_export_job("MyJob".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 10, 110, 1920, 1080, 24.0); let j = e.get_job(id).unwrap(); assert_eq!(j.name, "MyJob"); }
    #[test] fn t19() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_eq!(e.get_job(id).unwrap().settings.colorspace, "rec709"); }
    #[test] fn t20() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); let j = e.get_job(id).unwrap(); assert_eq!(j.settings.width, 1920); }
    #[test] fn t21() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 30.0); assert_eq!(e.get_job(id).unwrap().settings.fps, 30.0); }
    #[test] fn t22() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.queue_job(id); e.start_export(id); assert_eq!(e.get_job(id).unwrap().status, ExportStatus::Exporting); }
    #[test] fn t23() { let mut e = Exporter::new(); let i1 = e.create_export_job("E1".to_string(), ExportFormat::ProRes422, "/o/e1.mov".to_string(), 0, 300, 1920, 1080, 24.0); let i2 = e.create_export_job("E2".to_string(), ExportFormat::DNxHR, "/o/e2.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_eq!(e.get_job(i1).unwrap().settings.format, ExportFormat::ProRes422); }
    #[test] fn t24() { let mut e = Exporter::new(); e.create_export_job("E1".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.create_export_job("E2".to_string(), ExportFormat::DNxHR, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_eq!(e.job_count(), 2); }
    #[test] fn t25() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(e.get_job_mut(id).is_some()); }
    #[test] fn t26() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); assert!(!e.queue_job(id)); }
    #[test] fn t27() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.queue_job(id); assert!(!e.start_export(id)); }
    #[test] fn t28() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(!e.start_export(id)); e.start_export(id); assert!(!e.queue_job(id)); }
    #[test] fn t29() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.update_progress(id, 0.0); assert_eq!(e.get_job(id).unwrap().progress, 0.0); }
    #[test] fn t30() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); e.update_progress(id, 1.0); assert_eq!(e.get_job(id).unwrap().progress, 1.0); }
    #[test] fn t31() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); assert!(!e.complete_job(id.saturating_add(1))); }
    #[test] fn t32() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); assert!(!e.fail_job(id.saturating_add(1))); }
    #[test] fn t33() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(!e.cancel_job(id)); }
    #[test] fn t34() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(!e.update_progress(id, 0.5)); }
    #[test] fn t35() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(!e.complete_job(id)); }
    #[test] fn t36() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(!e.fail_job(id)); }
    #[test] fn t37() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(e.set_job_quality(id, 50)); }
    #[test] fn t38() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); e.start_export(id); assert!(!e.set_job_quality(id, 50)); }
    #[test] fn t39() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::ProRes422, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert!(!e.retry_job(id)); }
    #[test] fn t40() { let mut e = Exporter::new(); let id = e.create_export_job("E".to_string(), ExportFormat::H264, "/o/e.mov".to_string(), 0, 300, 1920, 1080, 24.0); assert_eq!(e.get_job(id).unwrap().settings.bitrate_mbps, 50); }
}
